//! One measured process of a `--timing` run, pinned with `taskset` to
//! the reserved CPU (`microbench_cpu.rs`) and watched while it runs:
//! every [`SAMPLE`], the CPU each of its threads last ran on, its own CPU
//! time and the reserved CPU's clock; around it, `/proc/stat`'s busy
//! time of the reserved CPU and its sibling and the machine's highest
//! thermal zone. It runs at the default priority, not xtask's nice 10:
//! pinned, it competes only on the reserved CPU. Nothing else on the
//! machine is touched.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::cpu::{Reservation, Ticks, busy_between, ticks};

/// How often a running process is sampled.
const SAMPLE: Duration = Duration::from_millis(50);

/// What one watched process did and what ran beside it.
#[derive(Clone, Debug, Default)]
pub struct Watched {
    /// Its stdout, then its stderr.
    pub output: String,
    /// It exited 0.
    pub passed: bool,
    /// Its wall time, spawn to exit.
    pub wall: Duration,
    /// Every CPU any of its threads was seen on.
    pub cpus_seen: BTreeSet<usize>,
    /// Its own CPU time at the last sample, in clock ticks.
    pub own_ticks: u64,
    /// Busy ticks of the reserved CPU over the run.
    pub reserved_busy: u64,
    /// Busy ticks of the sibling over the run.
    pub sibling_busy: u64,
    /// The reserved CPU's clock at each sample, MHz.
    pub mhz: Vec<u64>,
    /// The highest thermal zone before and after, °C; `None` when no
    /// zone read.
    pub celsius: [Option<u64>; 2],
}

/// The fields of a `/proc/<pid>/stat` line after its `(comm)`, the
/// first of them field 3, and its comm.
///
/// # Errors
/// No `)` in the line.
pub fn stat_fields(text: &str) -> Result<(&str, Vec<&str>), String> {
    let open = text
        .find('(')
        .ok_or_else(|| format!("a stat line without `(`: {text:?}"))?;
    let close = text
        .rfind(')')
        .ok_or_else(|| format!("a stat line without `)`: {text:?}"))?;
    Ok((
        &text[open + 1..close],
        text[close + 1..].split_whitespace().collect(),
    ))
}

/// Field `number` (1-based, as `man 5 proc` counts) of a stat line, a count.
///
/// # Errors
/// The line is short or the field is not a count.
pub fn stat_field(text: &str, number: usize) -> Result<u64, String> {
    let (_, fields) = stat_fields(text)?;
    fields
        .get(number.wrapping_sub(3))
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| format!("field {number} of a stat line is missing or not a count: {text:?}"))
}

/// Runs `exe` with `args` pinned to `at.cpu`, killed and refused past
/// `deadline`.
///
/// # Errors
/// It cannot start, a reading fails, or it outlives `deadline`.
pub fn run_pinned(
    exe: &Path,
    args: &[String],
    at: Reservation,
    deadline: Duration,
) -> Result<Watched, String> {
    let before = read_ticks()?;
    let mut watched = Watched {
        celsius: [hottest(), None],
        ..Watched::default()
    };
    let mut child = Command::new("taskset")
        .arg("-c")
        .arg(at.cpu.to_string())
        .arg(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "could not start taskset for {}: {e}; fix: install util-linux (taskset)",
                exe.display()
            )
        })?;
    let readers = [reader(child.stdout.take()), reader(child.stderr.take())];
    watched.passed = watch(&mut child, at, deadline, &mut watched)?;
    watched.output = readers.into_iter().map(collect).collect();
    let after = read_ticks()?;
    watched.reserved_busy = busy_between(&before, &after, at.cpu)?;
    watched.sibling_busy = at
        .sibling
        .map_or(Ok(0), |cpu| busy_between(&before, &after, cpu))?;
    watched.celsius[1] = hottest();
    Ok(watched)
}

/// Samples `child` until it exits; whether it exited 0.
fn watch(
    child: &mut Child,
    at: Reservation,
    deadline: Duration,
    into: &mut Watched,
) -> Result<bool, String> {
    let started = Instant::now();
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("waiting on the run: {e}"))?
        {
            into.wall = started.elapsed();
            return Ok(status.success());
        }
        if started.elapsed() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "a pinned vapors-microbench ran past its {} s deadline and was killed; fix: find \
                 what made it slow (the deadline is four times the slowest measured run)",
                deadline.as_secs()
            ));
        }
        sample(child.id(), at.cpu, into);
        std::thread::sleep(SAMPLE);
    }
}

/// One sample; a process that has just exited leaves nothing to read,
/// which is not an error.
fn sample(pid: u32, cpu: usize, into: &mut Watched) {
    into.cpus_seen.extend(thread_cpus(pid));
    if let Some(ticks) = own_ticks(pid) {
        into.own_ticks = ticks;
    }
    into.mhz.extend(clock_mhz(cpu));
}

/// The CPU each of `pid`'s threads last ran on, but taskset's own thread
/// before it sets the affinity and execs.
fn thread_cpus(pid: u32) -> Vec<usize> {
    let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    tasks
        .flatten()
        .filter_map(|task| std::fs::read_to_string(task.path().join("stat")).ok())
        .filter(|text| stat_fields(text).is_ok_and(|(comm, _)| comm != "taskset"))
        .filter_map(|text| stat_field(&text, 39).ok())
        .map(|seen| usize::try_from(seen).unwrap_or(usize::MAX))
        .collect()
}

/// `pid`'s own CPU time, user and system, in clock ticks.
fn own_ticks(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    Some(stat_field(&text, 14).ok()? + stat_field(&text, 15).ok()?)
}

/// `cpu`'s clock now, MHz.
fn clock_mhz(cpu: usize) -> Option<u64> {
    let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq");
    let khz = std::fs::read_to_string(path)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(khz / 1000)
}

fn read_ticks() -> Result<Ticks, String> {
    let text = std::fs::read_to_string("/proc/stat").map_err(|e| {
        format!("/proc/stat: {e}; fix: timings need Linux's /proc; run on the host")
    })?;
    ticks(&text)
}

/// The highest reading of `/sys/class/thermal/thermal_zone*/temp`, °C;
/// `None` when none reads.
fn hottest() -> Option<u64> {
    let zones = std::fs::read_dir("/sys/class/thermal").ok()?;
    zones
        .flatten()
        .filter_map(|zone| std::fs::read_to_string(zone.path().join("temp")).ok())
        .filter_map(|text| text.trim().parse::<u64>().ok())
        .max()
        .map(|milli| milli / 1000)
}

fn reader(stream: Option<impl Read + Send + 'static>) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stream) = stream {
            let _ = stream.read_to_string(&mut text);
        }
        text
    })
}

fn collect(handle: JoinHandle<String>) -> String {
    handle
        .join()
        .unwrap_or_else(|_| "(its output could not be read)".to_owned())
}

#[cfg(test)]
#[path = "microbench_watch_tests.rs"]
mod tests;

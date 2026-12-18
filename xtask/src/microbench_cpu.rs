//! The CPU a `cargo xtask microbench --timing` run measures on
//! (`docs/perf/microbench.md`, "Timings on a reserved core"): the
//! physical cores read from sysfs at run time, the busy time of each
//! logical CPU from `/proc/stat`, and the choice of the least busy core
//! that does not hold CPU 0. Choosing changes nothing on the machine:
//! affinity keeps our process on the CPU, not others off it, so the run
//! measures what else ran there (`microbench_watch.rs`).

use std::collections::BTreeMap;

/// The logical CPU the measured process is pinned to, and the other
/// logical CPU of its physical core, if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation {
    /// The CPU the measured process runs on.
    pub cpu: usize,
    /// Its SMT sibling. Nothing keeps other work off it, xtask's own
    /// sampling included; what ran there is measured as interference.
    pub sibling: Option<usize>,
}

/// Busy and total clock ticks of each logical CPU, by number.
pub type Ticks = BTreeMap<usize, (u64, u64)>;

/// The CPUs a sysfs CPU list names: `0,6`, `0-1` or a mix.
///
/// # Errors
/// A part that is not a number or a range of numbers, naming it.
pub fn cpu_list(text: &str) -> Result<Vec<usize>, String> {
    let number = |part: &str| {
        part.parse::<usize>()
            .map_err(|_| format!("a CPU list part {part:?} in {text:?} is not a number"))
    };
    let mut cpus = Vec::new();
    for part in text.trim().split(',') {
        match part.split_once('-') {
            Some((low, high)) => cpus.extend(number(low)?..=number(high)?),
            None => cpus.push(number(part)?),
        }
    }
    Ok(cpus)
}

/// Each physical core's logical CPUs, from `core_cpus_list` of each CPU
/// in `lists` (one per online CPU), each core once.
///
/// # Errors
/// A list that does not read, or none at all.
pub fn cores(lists: &[String]) -> Result<Vec<Vec<usize>>, String> {
    let mut cores: Vec<Vec<usize>> = Vec::new();
    for list in lists {
        let core = cpu_list(list)?;
        if !cores.contains(&core) {
            cores.push(core);
        }
    }
    if cores.is_empty() {
        return Err("no CPU topology read from /sys/devices/system/cpu/cpu*/topology".to_owned());
    }
    Ok(cores)
}

/// Busy and total ticks of each `cpuN` line of `/proc/stat`'s `text`;
/// busy is all but idle and iowait.
///
/// # Errors
/// A `cpuN` line with fewer than 8 counts, or a count that is not one.
pub fn ticks(text: &str) -> Result<Ticks, String> {
    let mut by_cpu = Ticks::new();
    for line in text.lines().filter(|line| line.starts_with("cpu")) {
        let mut fields = line.split_whitespace();
        let Some(Ok(cpu)) = fields
            .next()
            .map(|name| name["cpu".len()..].parse::<usize>())
        else {
            continue; // the `cpu` line of all CPUs together
        };
        let counts: Vec<u64> = fields
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| format!("a /proc/stat line with a count that is not one: {line:?}"))?;
        if counts.len() < 8 {
            return Err(format!(
                "a /proc/stat line with fewer than 8 counts: {line:?}"
            ));
        }
        let total: u64 = counts[..8].iter().sum();
        by_cpu.insert(cpu, (total - counts[3] - counts[4], total));
    }
    Ok(by_cpu)
}

/// Busy ticks of `cpu` between `before` and `after`.
///
/// # Errors
/// `cpu` missing from either reading.
pub fn busy_between(before: &Ticks, after: &Ticks, cpu: usize) -> Result<u64, String> {
    match (before.get(&cpu), after.get(&cpu)) {
        (Some((was, _)), Some((now, _))) => Ok(now.saturating_sub(*was)),
        _ => Err(format!("CPU {cpu} is missing from /proc/stat")),
    }
}

/// The core whose CPUs were least busy between `before` and `after`,
/// among cores whose every CPU is in `allowed` (this process's
/// `Cpus_allowed_list`, which its children inherit), leaving out the core
/// of CPU 0, which takes most interrupts.
///
/// # Errors
/// No such core, or a CPU missing from a reading.
pub fn choose(
    cores: &[Vec<usize>],
    allowed: &[usize],
    (before, after): (&Ticks, &Ticks),
) -> Result<Reservation, String> {
    let usable =
        |core: &&Vec<usize>| !core.contains(&0) && core.iter().all(|cpu| allowed.contains(cpu));
    let mut best: Option<(u64, &Vec<usize>)> = None;
    for core in cores.iter().filter(usable) {
        let busy = core
            .iter()
            .map(|&cpu| busy_between(before, after, cpu))
            .sum::<Result<u64, String>>()?;
        if best.is_none_or(|(least, _)| busy < least) {
            best = Some((busy, core));
        }
    }
    let (_, core) = best.ok_or_else(|| {
        format!(
            "no physical core but CPU 0's whose CPUs are all allowed here (allowed: {allowed:?}); \
                 fix: run from a shell whose CPU mask holds a whole core other than CPU 0's \
                 (`grep Cpus_allowed_list /proc/self/status`), on a machine of two cores or more"
        )
    })?;
    Ok(Reservation {
        cpu: core[0],
        sibling: core.get(1).copied(),
    })
}

#[cfg(test)]
#[path = "microbench_cpu_tests.rs"]
mod tests;

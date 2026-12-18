//! `vapors-microbench`'s command line: `<orders> <runs>`, and the build
//! it refuses.

use crate::build_profile::JUDGED;

/// The usage, named by every refusal.
pub const USAGE: &str = "cargo build --profile judged -p vapors-perf --bin vapors-microbench, then \
                         target/judged/vapors-microbench <orders> <runs>";

/// The order count and kept runs `args` name, without the program's name.
///
/// # Errors
/// Not exactly two arguments, or one that is not a count of 1 or more;
/// each names the usage.
pub fn arguments(args: impl Iterator<Item = String>) -> Result<(usize, usize), String> {
    let args: Vec<String> = args.collect();
    let [orders, runs] = args.as_slice() else {
        return Err(format!("give two counts, not {args:?}; {USAGE}"));
    };
    Ok((count("orders", orders)?, count("runs", runs)?))
}

fn count(what: &str, given: &str) -> Result<usize, String> {
    match given.parse::<usize>() {
        Ok(value) if value > 0 => Ok(value),
        _ => Err(format!(
            "{what} {given:?} is not a count of 1 or more; {USAGE}"
        )),
    }
}

/// Refuses a build of another profile than [`JUDGED`]: instruction counts
/// move with codegen units, so base and tree compare only in one profile.
///
/// # Errors
/// `built` is another profile, naming it and the usage.
pub fn judged_build(built: &str) -> Result<(), String> {
    if built == JUDGED {
        return Ok(());
    }
    Err(format!(
        "built with the {built} profile, whose instruction counts do not compare \
         with a judged build's; {USAGE}"
    ))
}

#[cfg(test)]
#[path = "microbench_args_tests.rs"]
mod tests;

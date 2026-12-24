//! `vapors-regions-measure`'s profile mode: one step (idle, narrow (the
//! viewport 1280 then 1000 px wide), edit1 or edit10, by `PROFILE_STEP`) repeated `PROFILE_TIMES` times inside
//! perf's window, the edits alternating their text so each repeat edits.
//! A single edit is too short for perf's sampling (2,500 a second at
//! most here), so its split by function needs repeats.

use vapors_perf::instructions::InstructionCounter;

/// Runs `step` `PROFILE_TIMES` times between perf's enable and disable,
/// printing its instructions per repeat.
///
/// # Errors
/// An unset or unparsed `PROFILE_TIMES`, a step not named here, or perf's
/// control failing.
pub(crate) fn repeat(
    counter: &mut InstructionCounter,
    step: &str,
    rows: usize,
    run: &dyn Fn(&str, &str),
) -> Result<(), String> {
    if !["idle", "narrow", "edit1", "edit10"].contains(&step) {
        return Err(format!(
            "PROFILE_STEP {step}: one of idle, narrow, edit1, edit10"
        ));
    }
    let times: u64 = std::env::var("PROFILE_TIMES")
        .map_err(|_| "PROFILE_STEP set without PROFILE_TIMES".to_owned())?
        .parse()
        .map_err(|e| format!("PROFILE_TIMES: {e}"))?;
    super::perf_control("enable")?;
    let before = counter.read()?;
    for at in 0..times {
        run(step, if at % 2 == 0 { "edited a" } else { "edited b" });
    }
    let after = counter.read()?;
    super::perf_control("disable")?;
    println!(
        "regions-profile step={step} rows={rows} times={times} per_repeat={}",
        (after - before) / times
    );
    Ok(())
}

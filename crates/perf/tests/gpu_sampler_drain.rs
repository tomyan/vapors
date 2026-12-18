//! GPU tier: the sampler drains each frame's held work after the frame,
//! outside its timed part, and keeps what each drain dropped beside the
//! frame (DEC-B-PERF).

use std::time::Instant;

use vapors_app::FrameTiming;
use vapors_gpu_harness::gpu_with;
use vapors_perf::gpu_time::FEATURES;
use vapors_perf::rows::{RowChange, Rows};
use vapors_perf::run::{Counts, Drained, Settings, Workload};
use vapors_perf::sampler::Sampler;
use vapors_platform::{App, Event, Frame, Next, Platform, Start};

const FEW: Settings = Settings { warmup: 1, runs: 3 };

/// Rows that note when each frame is entered and when each drain begins,
/// with what it dropped.
struct Noted {
    rows: Rows,
    entered: Vec<Instant>,
    drains: Vec<(Instant, Drained)>,
}

impl App for Noted {
    fn event(&mut self, event: Event, platform: &Platform) {
        self.rows.app().event(event, platform);
    }
    fn frame(&mut self, frame: &Frame<'_>) -> Next {
        self.entered.push(Instant::now());
        self.rows.app().frame(frame)
    }
    fn start(&mut self, start: &Start<'_>) -> Result<(), String> {
        self.rows.app().start(start)
    }
}

impl Workload for Noted {
    fn size(&self) -> (u32, u32) {
        self.rows.size()
    }
    fn change(&mut self, index: usize) {
        self.rows.change(index);
    }
    fn app(&mut self) -> &mut dyn App {
        self
    }
    fn check(&self, next: Next) -> Result<(), String> {
        self.rows.check(next)
    }
    fn counts(&self) -> Counts {
        self.rows.counts()
    }
    fn timing(&self) -> FrameTiming {
        self.rows.timing()
    }
    fn drain(&mut self) -> Drained {
        let began = Instant::now();
        let drained = self.rows.drain();
        self.drains.push((began, drained));
        drained
    }
}

#[test]
fn gpu_each_frames_drain_runs_after_its_timed_part_and_is_kept_beside_it() {
    // Given: rows inserted and removed on alternate frames
    let mut noted = Noted {
        rows: Rows::new(100, RowChange::Insert),
        entered: Vec::new(),
        drains: Vec::new(),
    };
    let gpu = gpu_with(FEATURES);

    // When
    let samples = Sampler::new(&gpu).sample(&mut noted, FEW).expect("ran");

    // Then: the kept frames follow the warmup, each with its own drain
    let kept: Vec<Drained> = noted.drains[FEW.warmup..FEW.warmup + FEW.runs]
        .iter()
        .map(|d| d.1)
        .collect();
    assert_eq!(samples.drained, kept);
    assert!(kept.iter().any(|d| d.items > 0), "a removal held: {kept:?}");
    // a drain inside the timed part would begin before the frame's
    // entry plus its measured wall time
    for (kept_index, took) in samples.frame.iter().enumerate() {
        let frame = kept_index + FEW.warmup;
        let timed_end = noted.entered[frame] + *took;
        assert!(noted.drains[frame].0 >= timed_end, "frame {frame}");
    }
}

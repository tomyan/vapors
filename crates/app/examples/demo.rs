//! A demo in a window:
//!
//! ```text
//! cargo run -p vapors-app --example demo -- hello
//! cargo xtask screenshot demo target/hello.png -- hello
//! ```
//!
//! With `--screenshot <png>` (which `cargo xtask screenshot` adds) it
//! makes the demo's `.pixels` inputs after the first frame, saves the
//! second, checks it against the `.pixels`, and exits 1 when a check
//! fails or the document was refused.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use vapors_app::ElementsApp;
use vapors_elements::Document;
use vapors_pixels::{DEFAULT_VIEWPORT, Image, Spec, failures, parse, section};
use vapors_platform::{App, Event, Frame, Next, Platform, Start, WindowOptions, run};

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("demo: {message}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("usage: demo <name> [--screenshot <png>]")?;
    let demo = vapors_demos::find(name)?;
    let shown = vapors_demos::document(&demo);
    let document = shown.document;
    let app = ElementsApp::new(Rc::clone(&document)).with_per_frame(shown.per_frame);
    let failure = app.failure();
    // The window is 640x400, so the default section is the one checked
    // here; `at` sections are checked offscreen by the gpu tier.
    let specs = parse(name, demo.pixels.unwrap_or_default())?;
    let spec = section(&specs, DEFAULT_VIEWPORT)?.clone();
    let shot = Shot::new(app, document, flag_value(&args, "--screenshot"), spec);
    let result = shot.result.clone();
    let options = WindowOptions {
        app_name: "demo".into(),
        title: format!("vapors demo: {name}"),
        width: 640,
        height: 400,
        decorations: true,
        app_id: None,
    };
    run(options, shot).map_err(|e| e.to_string())?;
    if let Some(message) = failure.get() {
        return Err(message);
    }
    result.borrow_mut().take().unwrap_or(Ok(()))
}

fn flag_value(args: &[String], flag: &str) -> Option<PathBuf> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
}

/// The app; after its first frame, the `.pixels` inputs; on the next,
/// the screenshot and its checks.
struct Shot {
    app: ElementsApp,
    document: Rc<RefCell<Document>>,
    path: Option<PathBuf>,
    spec: Spec,
    result: Rc<RefCell<Option<Result<(), String>>>>,
}

impl Shot {
    fn new(
        app: ElementsApp,
        document: Rc<RefCell<Document>>,
        path: Option<PathBuf>,
        spec: Spec,
    ) -> Self {
        Self {
            app,
            document,
            path,
            spec,
            result: Rc::default(),
        }
    }

    fn check(&self, frame: &Frame<'_>, path: &PathBuf) -> Result<(), String> {
        let rgba = vapors_renderer::read_rgba8(frame.device, frame.queue, frame.texture);
        let (width, height) = (frame.texture.width(), frame.texture.height());
        write_png(path, width, height, &rgba)?;
        println!(
            "screenshot written {} {width}x{height} adapter={}",
            path.display(),
            frame.adapter.get_info().name
        );
        #[allow(clippy::cast_possible_truncation)] // a display scale
        let image = Image {
            width,
            height,
            scale: frame.scale_factor as f32,
            rgba: &rgba,
        };
        let found = failures(&self.spec.checks, &image);
        if found.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{} fails the demo's pixel checks:\n  {}",
            path.display(),
            found.join("\n  ")
        ))
    }
}

/// The demo's first frame came before its painter was made at start.
const UNSTARTED: &str = "the demo's ElementsApp was not started before its first frame; fix: \
    forward App::start from Shot to the ElementsApp";

impl App for Shot {
    fn start(&mut self, start: &Start<'_>) -> Result<(), String> {
        self.app.start(start)
    }

    fn event(&mut self, event: Event, platform: &Platform) {
        self.app.event(event, platform);
    }

    fn tasks_woken(&mut self, platform: &Platform) {
        self.app.tasks_woken(platform);
    }

    /// Forwarded so the app drops what removals held after each present.
    fn drawn(&mut self, platform: &Platform) {
        self.app.drawn(platform);
    }

    /// The app's own answer, so a change that asks for no frame is not
    /// hidden: after the first frame the inputs (clicks and wheels) are
    /// made and the app says whether they changed anything; the
    /// screenshot is the frame that follows (or the first, when there
    /// are none).
    fn frame(&mut self, frame: &Frame<'_>) -> Next {
        let next = self.app.frame(frame);
        if !self.app.start_state().started() {
            *self.result.borrow_mut() = Some(Err(UNSTARTED.to_owned()));
            return Next::Exit;
        }
        let Some(path) = &self.path else { return next };
        if next == Next::Exit {
            return Next::Exit;
        }
        if frame.index == 0 && !self.spec.inputs.is_empty() {
            for input in &self.spec.inputs {
                vapors_demos::input(&self.document, input);
            }
            return self.app.next_after_frame();
        }
        *self.result.borrow_mut() = Some(self.check(frame, path));
        Next::Exit
    }
}

fn write_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("{}: {e}", path.display()))
}

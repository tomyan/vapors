//! The command line: `cargo xtask <command>`.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

/// Factory commands for the vapors workspace.
#[derive(Parser)]
#[command(name = "cargo xtask", version, about)]
pub struct Cli {
    /// Print the full output of every command, not only the failure lines.
    #[arg(long, global = true)]
    pub verbose: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Install the pinned tools and the pre-push hook; say what was done.
    Setup {
        /// On a CI runner: install tools only, no git hook.
        #[arg(long)]
        ci: bool,
    },
    /// Run everything CI runs, in CI's order, stopping at the first failure.
    Ci {
        /// A step not run, by name: for a caller that cannot run it and
        /// declares why at its call (`api_push.rs`); repeatable. A name
        /// ci has no step for is refused.
        #[arg(long)]
        except: Vec<String>,
    },
    /// Make API builder `<name>`'s clone and prove its sandbox's fences
    /// (docs/plans/api-builder.md); the builder is removed afterwards.
    ApiFences {
        /// The builder's name: ASCII letters, digits and `-`.
        name: String,
    },
    /// Build a slice with a headless session billed to the API, in the
    /// sandbox, counted against `<budget>` dollars (docs/plans/api-builder.md).
    ApiBuild {
        /// The builder's name: ASCII letters, digits and `-`.
        name: String,
        /// The brief: the session's prompt.
        brief: PathBuf,
        /// The most it may spend, in dollars, counted by the proxy.
        budget: f64,
        /// The model, which must have a price in `[api_build.prices]`.
        #[arg(long, default_value = "claude-sonnet-5-5")]
        model: String,
        /// A path prefix beyond `crates/` and `docs/` the branch may change
        /// (such as `xtask/`), when the brief names it; repeatable.
        #[arg(long)]
        allow: Vec<String>,
    },
    /// Inside an API builder's scope, before its sandbox: run the command
    /// if the scope's limits are in force.
    #[command(hide = true)]
    ApiScoped {
        #[arg(last = true)]
        command: Vec<String>,
    },
    /// Inside an API builder's sandbox: the session's MCP server,
    /// posting tool calls through the relay on loopback `port`.
    #[command(hide = true)]
    ApiMcpInner {
        #[arg(long)]
        port: u16,
    },
    /// Inside an API builder's sandbox: relay loopback `port` to the
    /// harness socket and run the command.
    #[command(hide = true)]
    ApiRelayInner {
        #[arg(long)]
        port: u16,
        #[arg(long)]
        socket: PathBuf,
        #[arg(last = true)]
        command: Vec<String>,
    },
    /// Check every pinned tool is installed at its pinned version.
    #[command(hide = true)]
    CheckTools,
    /// Check a crate in `[imports.<crate>]` is named only where listed (the `imports` step).
    CheckImports,
    /// Check no crate depends on what `[layers.forbid]` forbids it (the `layers` step).
    CheckLayers,
    /// Check no shipped build's dependency tree holds a `[server_only]` crate (the `builds` step).
    CheckBuilds,
    /// Check every source file is within `[files] max_lines` (the `files` step).
    #[command(hide = true)]
    CheckFiles,
    /// Print the quality signals: functions, complexity, files and field
    /// chains in the band from the guideline to the hard limit (nightly
    /// and on demand; advisory, never failing on a finding).
    Quality {
        /// Print the measurement the thresholds were set from instead:
        /// clippy's counts (a clippy run at threshold 1), the file-cap
        /// fit, and the agreement of this command's counts with clippy's.
        #[arg(long)]
        distributions: bool,
        /// Print every sample, one per line as `<metric>\t<value>\t<where>`,
        /// for checking the counts against clippy's.
        #[arg(long, conflicts_with = "distributions")]
        list: bool,
    },
    /// Write docs/gpu-limits.md from the adapters and limits wgpu reports here.
    GpuInfo,
    /// Run a windowed example under Xvfb and save its frame as a PNG.
    Screenshot {
        /// Example (or, with --bin, binary) of a package in `[screenshot] packages`.
        example: String,
        /// Run a binary of that package instead of an example.
        #[arg(long)]
        bin: bool,
        /// Where to write the PNG.
        out: PathBuf,
        /// Fail unless the centre pixel is this colour, as `r,g,b`.
        #[arg(long)]
        expect: Option<String>,
        /// Arguments passed to the example after `--`, such as `--open file.png`.
        #[arg(last = true)]
        example_args: Vec<String>,
    },
    /// Lint the web package for wasm32-unknown-unknown (the `wasm` CI step).
    Wasm,
    /// Build the web package with trunk into target/web.
    Web {
        /// A debug build into target/web-debug, for `check_dev_keys`.
        #[arg(long)]
        debug: bool,
    },
    /// Build main's page and serve it on the tailnet where [serve] says; print the URL.
    Serve {
        /// Replace another target mounted where [serve] says.
        #[arg(long)]
        replace: bool,
    },
    /// trunk's post-build hook: version.json and `?v=<build>` on the
    /// page's own files in trunk's staging directory.
    StampPage,
    /// Send the walk's frames and facts to a model for the UX checklist's
    /// judged items (settings: `[ux]` in .config/factory.toml).
    UxReview {
        /// Build the request and print its estimated tokens and worst-case
        /// cost; send nothing.
        #[arg(long)]
        dry_run: bool,
        /// Also post the report as a comment on this pull request.
        #[arg(long)]
        pr: Option<u32>,
        /// Count `ux.model`'s input tokens for each frame size, low and
        /// high detail, and print its row for `ux_models`.
        #[arg(long, conflicts_with_all = ["dry_run", "pr"])]
        measure_image_cost: bool,
    },
    /// Rebuild the web package on save (trunk serve, debug) behind the tailnet https proxy.
    Dev {
        /// A key for the debug page, as `<provider>=<file>` (anthropic or
        /// openai); the file must be mode 600. Repeat for each provider.
        #[arg(long = "key", value_name = "PROVIDER=FILE")]
        keys: Vec<String>,
        /// Replace another target mounted on [dev] https.
        #[arg(long)]
        replace: bool,
    },
    /// Run vapors-perf's scaling judge over every change, in release, on a clean tree.
    Scaling,
    /// Compare the microbench's instruction counts, built judged, at a base
    /// revision and this clean tree (docs/perf/microbench.md); exits 1 when
    /// one rises past the allowed limit or a verdict is withheld for noise.
    Microbench {
        /// The base revision; the merge-base with origin/main by default.
        #[arg(long)]
        base: Option<String>,
        /// Also time each scenario's wall clock on a reserved core and
        /// print an advisory verdict; only in a window the coordinator grants.
        #[arg(long)]
        timing: bool,
    },
    /// Run every step of .github/workflows/ci.yml here, in order, ending `gate: pass <sha>`.
    Gate {
        /// Post the gate's last lines to this pull request (`--pr` alone:
        /// the PR whose head is this branch), checking its head is HEAD.
        #[arg(long, num_args = 0..=1, value_name = "N")]
        // Allowed: clap's form for a flag whose value may be left out
        // (`--pr` alone, `--pr N`), so the two cases need no sentinel.
        #[allow(clippy::option_option)]
        pr: Option<Option<u64>>,
    },
    /// One pass of the merge queue (`[queue]`): merge or gate the first
    /// ready PR, log every decision.
    Queue {
        /// Judge and log what would be done, doing none of it.
        #[arg(long)]
        dry_run: bool,
    },
    /// Check formatting and lints without running tests.
    Lint,
    /// Capture saved Chromium references for the paint tests, on request
    /// only, into crates/elements-corpus/fixtures/references/: `all`, or
    /// `<fixture> <scale> [<state>]`. Look at each before committing it.
    Reference {
        /// `all`, or a paint fixture, its scale and optionally a state.
        #[arg(required = true, num_args = 1..=3)]
        target: Vec<String>,
    },
    /// Check dependencies with cargo-deny: advisories, bans, licences, sources;
    /// then the skill starter's own lock, advisories only.
    Deny,
    /// Fail naming each file where ./xtask differs from <sibling>/xtask.
    CheckXtaskTwin {
        /// The sibling checkout, such as ../vapors.
        sibling: PathBuf,
    },
    /// Keep xtask's ci, test and gate runs from starting, for a timed run:
    /// `quiet <minutes> -- <command>`, `quiet hold [<minutes>]` (15 by
    /// default), or `quiet release`. A hold ends at its deadline.
    Quiet {
        /// The form and its arguments.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run one test tier (default: unit).
    Test {
        /// Which tier to run.
        #[arg(long, value_enum, default_value_t = Tier::Unit)]
        tier: Tier,
    },
}

/// A group of tests with the same requirements.
#[derive(Clone, Copy, ValueEnum)]
pub enum Tier {
    /// Needs nothing beyond the toolchain. Runs on every save.
    Unit,
    /// Needs a GPU adapter; `VAPORS_GPU_ADAPTER` names which. Fails, never skips, without one.
    Gpu,
    /// Needs what only the host has (bwrap making a user namespace); run by ci and the gate,
    /// never in an API builder's sandbox.
    Host,
    /// The private SDK harness's host tests, which the host tier leaves out; never run by ci,
    /// ci.yml or the gate.
    SdkHost,
    /// Needs hardware performance counters and a GPU adapter; run in a quiet window, never by ci.
    Pmu,
}

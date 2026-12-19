//! `larp`: the command-line front end.
//!
//! Every command reads the user's own files and writes only to stdout or to
//! the user's cache directory (outside the repository).

/// `println!` for this crate, which does not panic when the line cannot be
/// written ([`larp_core::out`]): from a hook the title calls that ends the
/// game. Before the modules, so all of them use it; tests keep the standard one.
#[cfg(not(test))]
macro_rules! println {
    ($($line:tt)*) => {
        ::larp_core::out::stdout(format_args!($($line)*))
    };
}
/// `eprintln!` likewise.
#[cfg(not(test))]
macro_rules! eprintln {
    ($($line:tt)*) => {
        ::larp_core::out::stderr(format_args!($($line)*))
    };
}

mod agility;
mod census;
mod copyback;
mod first_person_fov;
mod heap_events;
mod hooks;
mod inspect;
mod mips;
mod mods;
mod pieces;
mod rain;
mod record_room;
mod report;
mod run;
mod shader;
mod subrender;
mod translate;
mod weather;
mod whats_new;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

/// The process's allocator: mimalloc v3 (3.3.2), whose per-thread heaps
/// keep the translation workers and the recording threads from queueing on
/// the system heap's locks. Only Rust's global allocator goes through
/// mimalloc; the title's CRT `malloc`, `XMemVirtualAlloc`, D3D12 and the
/// driver keep the system's heaps and `VirtualAlloc`.
#[cfg(not(feature = "diagnostics"))]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "diagnostics")]
#[global_allocator]
static HEAP: larp_gpu::Counting<mimalloc::MiMalloc> = larp_gpu::Counting(mimalloc::MiMalloc);

/// mimalloc commit tuning, from DarlingLucia `03ad2d8` (on the MiniXS
/// v2.1 base): purge freed pages after 200 ms instead of v3's 1000 ms and
/// commit page memory on demand, part of the lower commit charge of
/// DarlingLucia's v2.1.1 low-spec preset. Enum ids of `mi_option_e` in the mimalloc v3 the
/// `mimalloc` 0.1.52 / `libmimalloc-sys` 0.1.49 crates build (their default;
/// no `v2` feature here), checked against `c_src/mimalloc/v3/include/mimalloc.h`:
/// `mi_option_purge_delay` = 15, `mi_option_page_commit_on_demand` = 40.
/// Recheck both when bumping `libmimalloc-sys` (v2 has no
/// `page_commit_on_demand`; its option list ends at 38).
#[cfg(windows)]
const MI_OPTION_PURGE_DELAY: i32 = 15;
#[cfg(windows)]
const MI_OPTION_PAGE_COMMIT_ON_DEMAND: i32 = 40;

#[cfg(windows)]
unsafe extern "C" {
    // Exported by the mimalloc library the `mimalloc` crate links (without
    // its `extended` feature the binding is not re-exported).
    fn mi_option_set_default(option: i32, value: std::ffi::c_long);
}

/// Sets mimalloc's defaults (DarlingLucia / MiniXS tuning above). Defaults
/// only: a `MIMALLOC_PURGE_DELAY` / `MIMALLOC_PAGE_COMMIT_ON_DEMAND`
/// environment variable marks its option initialised and still wins.
#[cfg(windows)]
fn tune_allocator() {
    // SAFETY: writes mimalloc's option table for valid v3 option ids only.
    unsafe {
        mi_option_set_default(MI_OPTION_PURGE_DELAY, 200);
        mi_option_set_default(MI_OPTION_PAGE_COMMIT_ON_DEMAND, 1);
    }
}

/// The build's identity (`build.rs` `build_id`), kept in the executable as
/// `VODKA-BUILD-ID:<id>;` for the release script to check and logged at start.
#[used]
static BUILD_ID: &str = concat!("VODKA-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

#[derive(Parser)]
#[command(
    name = "vodka",
    version,
    about = "VODKA — Run an Xbox Series title natively on Windows"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Replay a private descriptor table trace on the CPU with the title closed.
    #[cfg(feature = "replay")]
    ReplayTables {
        /// Complete .vkt captured with LARP_TABLE_REPLAY_CAPTURE.
        capture: PathBuf,
        /// New directory for the verification report and timing samples.
        #[arg(long)]
        out: PathBuf,
        /// Even number of four-slot control blocks, from 2 through 64.
        #[arg(long, default_value_t = 12)]
        iterations: u32,
        /// Number of worker threads across independent recorded lanes.
        #[arg(long, default_value_t = 1)]
        workers: usize,
    },
    /// Replay one private HDR sharpening capture without starting the title.
    #[cfg(feature = "replay")]
    Replay {
        /// A complete .vkr captured with LARP_REPLAY_CAPTURE.
        capture: PathBuf,
        /// New directory for raw samples, metadata and HLSL.
        #[arg(long)]
        out: PathBuf,
        /// Trusted local compute DXIL. Defaults to the tiled version of the same shader.
        #[arg(long)]
        candidate: Option<PathBuf>,
        /// Even number of ABBA/BAAB blocks in each of A/A and A/B.
        #[arg(long, default_value_t = 24)]
        blocks: u32,
    },
    /// Summarise one PE image: headers, sections, imports, TLS, build id.
    Inspect {
        file: PathBuf,
        /// List every imported function.
        #[arg(long)]
        imports: bool,
        /// List every exported function.
        #[arg(long)]
        exports: bool,
    },
    /// Aggregate the imports of every PE image under the given paths and
    /// show which ones our runtime covers. Defaults to the game directory
    /// (`LARP_GAME_DIR`).
    Census {
        paths: Vec<PathBuf>,
        /// Do not count host pass-through as covered.
        #[arg(long)]
        strict: bool,
        /// List every missing `dll!function`, most used first.
        #[arg(long)]
        missing: bool,
    },
    /// List the `dll!export` pairs an import library describes.
    LibExports {
        lib: PathBuf,
        /// List every export, not just per-DLL counts.
        #[arg(long)]
        list: bool,
    },
    /// Find shader containers in files or directories (also inside engine
    /// archives, if uncompressed) and report their layout.
    ShaderInfo {
        paths: Vec<PathBuf>,
        /// Print one line per container found.
        #[arg(long)]
        verbose: bool,
        /// Also list the decoded native instructions (implies --verbose).
        #[arg(long)]
        disasm: bool,
    },
    /// Run every shader found (containers, SGD5 files) through the
    /// translator and report what it cannot handle yet.
    Translate {
        paths: Vec<PathBuf>,
        /// Check emitted DXIL with dxil.dll's validator (`LARP_DXIL`,
        /// else the newest Windows SDK's).
        #[arg(long)]
        validate: bool,
        /// Also create a host D3D12 pipeline for each emitted shader.
        #[arg(long)]
        pipelines: bool,
        /// Print one line per program and outcome.
        #[arg(long)]
        list: bool,
        /// Worker threads (default: every logical core; with --pipelines
        /// 3/4 of them, 2 to 24, fewer on low commit headroom).
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Pre-warm the gameplay disk shader cache (`LARP_CACHE_DIR/shaders`)
    /// using the exact same host device limits and cache key as `larp run`.
    PrepareShaders {
        paths: Vec<PathBuf>,
        /// Also warm host D3D12 pipelines for each translated shader (alias for full).
        #[arg(long, conflicts_with = "prepare_mode")]
        pipelines: bool,
        /// Choose offline preparation. Without either flag, only translate shaders.
        #[arg(long, value_enum)]
        prepare_mode: Option<translate::PrepareMode>,
        /// Worker threads. Pipeline checks default to 3/4 of logical CPUs,
        /// capped at 24 (8 on AMD). Low memory can reduce concurrency.
        #[arg(long)]
        jobs: Option<usize>,
    },
    /// Prepare, map and bind a title executable; with --execute, run it.
    Run {
        exe: PathBuf,
        /// What unimplemented imports do when called.
        #[arg(long, value_enum, default_value_t = Unimplemented::Trap)]
        unimplemented: Unimplemented,
        /// Disable host pass-through (everything must be implemented by us).
        #[arg(long)]
        strict: bool,
        /// Actually start the title. Without it, stop after binding.
        #[arg(long)]
        execute: bool,
        /// The console model the title sees (device type, memory). Without
        /// it, `LARP_CONSOLE` (`x` or `s`), else by the card's memory:
        /// Series S under 12 GB, Series X from there.
        #[arg(long, value_enum)]
        console: Option<Console>,
        /// Target in MB for lowering texture and geometry category budgets,
        /// relative to the console's streaming pool. The native total pool
        /// stays available for required loads. The title drops levels to fit
        /// the category targets.
        #[arg(long, value_name = "MB")]
        stream_budget: Option<u64>,
        /// The budget of the card's memory the layer goes by, in MB, in
        /// place of the system's where it is lower: for a card other
        /// programs share, or to run as a smaller card.
        #[arg(long, value_name = "MB")]
        card_budget: Option<u64>,
        /// Arguments for the title, after `--` (it reads the whole command
        /// line; a title that relaunches itself passes some).
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    /// Show the paths the environment gives (`LARP_GAME_DIR`,
    /// `LARP_CACHE_DIR`, `LARP_DATA_DIR`) and check them.
    Config,
    /// Put NVIDIA's shader heap setting into this program's driver profile
    /// (`larp-gpu` `nvprofile.rs`). Exit code 0 set, 1 failed, 2 needs
    /// administrator rights, 3 nothing to do here.
    // VILauncher reports the hyphenated spelling (#668).
    #[command(visible_alias = "nv-profile")]
    Nvprofile,
    /// Write one text file to send when asking for help: this PC, the LARP_*
    /// settings, each game's settings files and the end of its logs.
    Report,
}

#[derive(Clone, Copy, ValueEnum)]
enum Unimplemented {
    Trap,
    Zero,
}

#[derive(Clone, Copy, ValueEnum)]
enum Console {
    SeriesX,
    SeriesS,
}

/// Fork: a plain cargo build has no launcher to name the folders beside the
/// executable, so what `scripts\get-runtimes.ps1` and the build put there is
/// named here, for every variable that is not set already:
/// `dlss\nvngx_dlss.dll` as `LARP_DLSS_PATH`, and
/// `fsr\amd_fidelityfx_loader_dx12.dll` as `LARP_FSR_PATH`. With the mesh
/// shader patch there (`d3d12.dll`, a card without mesh shaders),
/// PascalVODKA's settings for those cards, as its own launch script
/// (`Run-Pascal.cmd`) has them: far shadow mesh draws left out, the
/// indirect-light stand-in on (interiors are dark without it), and the three
/// indirect-light programs left out that walk ray-tracing structures nothing
/// builds there, which leaves grain indoors; and VODKA v0.7.2's promoted
/// bindings off, which the stand-in was not written for.
///
/// The patch counts only when its `meshemu\` folder is there too and the main
/// card is one without mesh shaders: one left over from a GTX 10 (a new card,
/// or a spare GTX 1080 beside an RTX) neither sets those values nor is loaded
/// in place of Windows' own Direct3D 12 ([`MeshPatch::LeftOver`]).
fn bundled_defaults() -> MeshPatch {
    let Some(beside) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf)) else {
        return MeshPatch::None;
    };
    let patch = mesh_patch(&beside);
    let in_use = matches!(patch, MeshPatch::InUse);
    let unset = |name: &str| !std::env::var_os(name).is_some_and(|v| !v.is_empty());
    let mut defaults: Vec<(&str, std::ffi::OsString, &str)> = Vec::new();
    if unset("LARP_DLSS_PATH") && beside.join("dlss").join("nvngx_dlss.dll").is_file() {
        defaults.push(("LARP_DLSS_PATH", beside.join("dlss").into(), "dlss\\nvngx_dlss.dll beside vodka.exe"));
    }
    if unset("LARP_FSR_PATH") && beside.join("fsr").join("amd_fidelityfx_loader_dx12.dll").is_file() {
        defaults.push(("LARP_FSR_PATH", beside.join("fsr").into(), "fsr\\ beside vodka.exe"));
    }
    if unset("LARP_SKIP_SHADOW_MESH") && in_use {
        defaults.push(("LARP_SKIP_SHADOW_MESH", "far".into(), "GTX 10 patch in use"));
    }
    if in_use {
        for (name, value) in [
            ("LARP_AMBIENT", "0.8"),
            ("LARP_AMBIENT_ASIDE", "1"),
            ("LARP_SKIP_PIPELINES", "f22a76fcb967ee59,b58eb3ca6ee46427,f607780aa8e502d0"),
            // The stand-in finds the light's images among the resolve's table
            // entries; v0.7.2's promoted bindings move many of them to root
            // views, and it then gave up on about 70% of frames on a GTX 1080:
            // the light flashed and faces turned black.
            ("LARP_PROMOTE_BINDINGS", "0"),
            // Device-removed data, so a crash's report names the command and
            // the address (two crashes on a GTX 1080 said only "removed"); hw:
            // recorded only, the work is sent as without it.
            ("LARP_D3D12_DRED", "hw"),
            // Run-Pascal.cmd's tested value: a camera turn of 8 degrees or
            // more in a frame shows the real frame, not a generated smear.
            ("LARP_FG_TURN_RESET", "8"),
        ] {
            if unset(name) {
                defaults.push((name, value.into(), "GTX 10 patch in use"));
            }
        }
        let live = beside.join("ambient-live.txt");
        if unset("LARP_AMBIENT_LIVE") && live.is_file() {
            defaults.push(("LARP_AMBIENT_LIVE", live.into(), "GTX 10 patch in use, ambient-live.txt beside vodka.exe"));
        }
    }
    let said = defaults.iter().map(|(name, value, why)| format!("{name}={} ({why})", value.to_string_lossy())).collect();
    let _ = BUNDLED.set(said);
    for (name, value, _) in defaults {
        // SAFETY: the first statement of `main`, before any other thread is started.
        unsafe { std::env::set_var(name, value) };
    }
    patch
}

/// The setup block at the start of a run (plan item 45): what this PC is
/// (`larp_gpu::setup`), then every `LARP_*` in effect and where it came
/// from: this build's folder ([`bundled_defaults`]) or the environment (a
/// launcher, a script, the user).
fn report_setup() {
    for line in larp_gpu::setup::lines() {
        tracing::info!("{line}");
    }
    if let Some(limit) = larp_gpu::setup::commit_limit().filter(|&l| l < larp_gpu::setup::LOW_COMMIT_LIMIT) {
        tracing::warn!(
            commit_limit_gib = limit >> 30,
            "Windows lets programs use little memory here (memory plus page file under 32 GiB): the game can end for \
             want of it. Let Windows manage the page file size (System > About > Advanced system settings > \
             Performance > Advanced > Virtual memory), or give it more room on a drive with free space"
        );
    }
    let bundled: Vec<&str> = BUNDLED.get().into_iter().flatten().filter_map(|l| l.split('=').next()).collect();
    let mut set: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned())))
        .filter(|(k, _)| k.starts_with("LARP_"))
        .collect();
    set.sort();
    for (name, value) in set {
        let from = if bundled.contains(&name.as_str()) { "this build's folder" } else { "the environment" };
        tracing::info!("setting: {name}={value} (from {from})");
    }
}

/// What [`bundled_defaults`] set, and why, for the log once it is open.
static BUNDLED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// The GTX 9 / 10 mesh shader patch beside the program (`d3d12.dll`, which
/// Windows loads before its own, and `meshemu\`).
enum MeshPatch {
    None,
    /// There, and the main card has no mesh shaders (or DXGI named none).
    InUse,
    /// There, but for another card: this one (or its `meshemu\` folder is missing).
    LeftOver(String),
    /// Not there, and the main card (this one) has no mesh shaders.
    Missing(String),
}

fn mesh_patch(beside: &std::path::Path) -> MeshPatch {
    if !beside.join("d3d12.dll").is_file() {
        return match larp_gpu::console::main_card() {
            Some(card) if larp_gpu::console::without_mesh_shaders(&card) => MeshPatch::Missing(card),
            _ => MeshPatch::None,
        };
    }
    if !beside.join("meshemu").is_dir() {
        return MeshPatch::LeftOver("its meshemu folder is missing".into());
    }
    match larp_gpu::console::main_card() {
        Some(card) if !larp_gpu::console::without_mesh_shaders(&card) => MeshPatch::LeftOver(card),
        _ => MeshPatch::InUse,
    }
}

/// Whether the patch is used; for one left over, whether Windows' own
/// Direct3D 12 was loaded first (`main`), so that the patch is not.
fn report_mesh_patch(patch: &MeshPatch, windows_d3d12: bool) {
    for line in BUNDLED.get().into_iter().flatten() {
        tracing::info!("set beside the build: {line}");
    }
    match patch {
        MeshPatch::LeftOver(why) => {
            tracing::warn!(
                why = why.as_str(),
                windows_own_loaded = windows_d3d12,
                "the GTX 10 patch (d3d12.dll beside vodka.exe) is not for this card: left out, with its settings; delete d3d12.dll and meshemu\\ to stop this message"
            );
        }
        MeshPatch::InUse => tracing::info!("the GTX 10 patch (d3d12.dll + meshemu\\ beside vodka.exe) is in use, with its settings"),
        MeshPatch::Missing(card) => tracing::warn!(
            card = card.as_str(),
            "this card has no mesh shaders and the GTX 10 patch (d3d12.dll + meshemu\\ beside vodka.exe) is not there: \
             most of the world will not be drawn. Rebuild on this PC (the build puts it in place) or copy \
             third-party\\meshemu\\ (d3d12.dll, meshemu\\) beside vodka.exe"
        ),
        MeshPatch::None => {}
    }
}

/// `LARP_CONSOLE`'s console, for a launcher that cannot pass `--console`.
fn console_word(word: &str) -> Option<Console> {
    match word.trim().to_ascii_lowercase().as_str() {
        "x" | "series-x" => Some(Console::SeriesX),
        "s" | "series-s" => Some(Console::SeriesS),
        _ => None,
    }
}

/// Fork: the console of a run that names none with `--console`.
fn default_console() -> Console {
    if let Some(word) = std::env::var("LARP_CONSOLE").ok().filter(|v| !v.trim().is_empty()) {
        if let Some(console) = console_word(&word) {
            return console;
        }
        tracing::warn!(word, "LARP_CONSOLE: expects x or s; the card's memory decides");
    }
    let Some((console, memory)) = larp_hle::console::for_this_card() else {
        return Console::SeriesX;
    };
    tracing::info!(
        console = console.name(),
        card_mb = memory >> 20,
        "console chosen by the card's memory (--console or LARP_CONSOLE=x|s names one)"
    );
    match console {
        larp_hle::console::Console::SeriesX => Console::SeriesX,
        larp_hle::console::Console::SeriesS => Console::SeriesS,
    }
}

fn main() -> Result<()> {
    let mesh_patch = bundled_defaults();
    agility::choose();
    // Before anything else can load the d3d12.dll beside the program.
    let windows_d3d12 = matches!(mesh_patch, MeshPatch::LeftOver(_)) && larp_gpu::console::load_system_d3d12();
    #[cfg(windows)]
    tune_allocator();
    larp_core::logging::init();
    // Upstream PR #3271 (mirrors that turn lit shadow detail black, #2696,
    // #2862): a current-frame resolve for one mirror program. Fork: only with
    // LARP_MIRROR_CURRENT=1 until it is seen in a mirror.
    if larp_core::switch::on("LARP_MIRROR_CURRENT") {
        larp_gpu::pipeline::install_mirror_resolve(include_bytes!(concat!(env!("OUT_DIR"), "/mirror_current.dxil")));
        tracing::info!("mirrors: current-frame resolve for 77f4be0b85760239 (LARP_MIRROR_CURRENT)");
    }
    struct LogFlushGuard;
    impl Drop for LogFlushGuard {
        fn drop(&mut self) {
            larp_core::logging::flush();
        }
    }
    let _log_flush = LogFlushGuard;
    report_mesh_patch(&mesh_patch, windows_d3d12);
    agility::report();
    // The baseline launcher inspects this marker before starting a v3 binary
    // on older CPUs. Leave custom builds targeting a lower baseline alone.
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "avx2",
        target_feature = "bmi1",
        target_feature = "bmi2",
        target_feature = "f16c",
        target_feature = "fma",
        target_feature = "lzcnt",
        target_feature = "movbe",
        target_feature = "popcnt",
        target_feature = "sse4.2",
        target_feature = "cmpxchg16b",
    ))]
    std::hint::black_box("VODKA-CPU:x86-64-v3;");
    // Logs the whole marker so link-time optimisation cannot drop its text.
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        build = std::hint::black_box(BUILD_ID),
        "vodka build"
    );
    larp_tracy::thread_name("larp-main");
    larp_tracy::wait_for_profiler();
    let cli = Cli::try_parse().unwrap_or_else(|error| {
        larp_core::logging::flush();
        error.exit()
    });
    match cli.command {
        #[cfg(feature = "replay")]
        Command::ReplayTables { capture, out, iterations, workers } => {
            larp_gpu::tablefill::replay::run(&capture, &out, iterations, workers)
                .map_err(anyhow::Error::msg)
        }
        #[cfg(feature = "replay")]
        Command::Replay { capture, out, candidate, blocks } => {
            larp_gpu::sharpen::replay::run(&capture, &out, candidate.as_deref(), blocks)
                .map_err(anyhow::Error::msg)
        }
        Command::Inspect {
            file,
            imports,
            exports,
        } => inspect::run(&file, imports, exports),
        Command::Census {
            paths,
            strict,
            missing,
        } => census::run(paths, strict, missing),
        Command::LibExports { lib, list } => inspect::lib_exports(&lib, list),
        Command::ShaderInfo {
            paths,
            verbose,
            disasm,
        } => shader::run(paths, verbose || disasm, disasm),
        Command::Translate {
            paths,
            validate,
            pipelines,
            list,
            jobs,
        } => {
            // `LARP_VIEW_LIMIT=<null slot>`: translate as on a host whose view heap is capped
            // there, with the end of the title's slots that follows from it.
            if let Some(n) = std::env::var("LARP_VIEW_LIMIT").ok().and_then(|v| v.parse().ok()) {
                larp_hle::translate_as_host(n);
            }
            if pipelines {
                larp_loader::report_unhandled_crashes();
            }
            translate::run(paths, validate, pipelines, list, jobs)
        }
        Command::PrepareShaders {
            paths,
            pipelines,
            prepare_mode,
            jobs,
        } => {
            use translate::PrepareMode;
            // Include the faulting module in the launcher's current-run diagnostics.
            larp_loader::report_unhandled_crashes();
            let mode = prepare_mode.unwrap_or(if pipelines { PrepareMode::Full } else { PrepareMode::Fast });
            translate::prepare_shaders(paths, mode, jobs)
        }
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
            stream_budget,
            card_budget,
            title_args,
        } => {
            // A title that relaunched itself: the old process (and its helpers)
            // must be gone before this one starts its own (`run` checks again,
            // then for nothing: the wait takes its variable).
            larp_hle::modules::lifecycle::wait_for_previous();
            if execute {
                report_setup();
            }
            // Mods load before the title is mapped and started, as LarpCity's do.
            if execute {
                whats_new::at_start();
                mods::start_ultrawide(exe.parent());
                mods::load_mods();
            }
            // Fork: a launcher that cannot pass `--stream-budget` or
            // `--card-budget` can set them in the environment instead (MB).
            let from_env = |name: &str| std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok());
            let stream_budget = stream_budget.or_else(|| from_env("LARP_STREAM_BUDGET"));
            let card_budget = card_budget.or_else(|| from_env("LARP_CARD_BUDGET"));
            let console = console.unwrap_or_else(default_console);
            run::run(&exe, unimplemented, strict, execute, console, stream_budget, card_budget, &title_args)
        }
        Command::Config => show_config(),
        Command::Nvprofile => {
            let status = larp_hle::nvprofile::command();
            larp_core::logging::flush();
            std::process::exit(status)
        }
        Command::Report => report::run(),
    }
}

fn show_config() -> Result<()> {
    let cfg = larp_core::Config::load()?;
    let game = match &cfg.game_dir {
        Some(p) if p.exists() => format!("{}", p.display()),
        Some(p) => format!("{}  (does not exist)", p.display()),
        None => "(not set)".to_owned(),
    };
    println!("game_dir    : {game}");
    println!("cache_dir   : {}", cfg.cache_dir.display());
    println!("data_dir    : {}", cfg.data_dir.display());
    for p in cfg.game_dir.iter().chain([&cfg.cache_dir, &cfg.data_dir]) {
        if let Err(e) = larp_core::ensure_outside_repo(p) {
            println!("POLICY VIOLATION: {e}");
        }
    }
    Ok(())
}

/// Paths given on the command line, or the game directory (`LARP_GAME_DIR`).
pub(crate) fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    if !paths.is_empty() {
        return Ok(paths);
    }
    let game = larp_core::Config::load()?.game_dir;
    anyhow::ensure!(game.is_some(), "no paths given and LARP_GAME_DIR is not set");
    Ok(game.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn nvprofile_answers_to_nv_profile_too() {
        for name in ["nvprofile", "nv-profile"] {
            let cli = Cli::try_parse_from(["vodka", name]).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(matches!(cli.command, Command::Nvprofile), "{name}");
            let help = Cli::try_parse_from(["vodka", name, "--help"]).err().expect("subcommand help");
            assert_eq!(help.kind(), ErrorKind::DisplayHelp, "{name}");
        }
        assert!(Cli::try_parse_from(["vodka", "nv_profile"]).is_err());
    }

    #[test]
    fn a_run_names_its_console_or_leaves_it_to_the_card() {
        let console = |args: &[&str]| match Cli::try_parse_from([&["vodka", "run", "title.exe"], args].concat()) {
            Ok(Cli { command: Command::Run { console, .. } }) => console,
            _ => panic!("{args:?}"),
        };
        assert!(console(&[]).is_none());
        assert!(matches!(console(&["--console", "series-s"]), Some(Console::SeriesS)));
        assert!(matches!(console(&["--console", "series-x"]), Some(Console::SeriesX)));
        assert!(matches!(console_word(" S "), Some(Console::SeriesS)));
        assert!(matches!(console_word("series-x"), Some(Console::SeriesX)));
        assert!(console_word("one").is_none());
    }

    #[test]
    fn nvprofile_alias_is_visible_in_help() {
        let help = Cli::try_parse_from(["vodka", "--help"]).err().expect("top-level help");
        assert_eq!(help.kind(), ErrorKind::DisplayHelp);
        let text = help.to_string();
        assert!(text.split_whitespace().any(|word| word == "nvprofile"), "{text}");
        assert!(text.contains("nv-profile"), "{text}");
    }
}

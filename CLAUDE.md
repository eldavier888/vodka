# VODKA fork (eldavier888/vodka) — working notes

The title (Xbox Series build 1.0.2.1) on Windows through VODKA, a Rust Xbox Series
compatibility layer. This fork = upstream skuza-oss/vodka + PascalVODKA (GTX 10 support)
+ our own changes. AmericasLauncher builds `main` of this fork with
`cargo +stable-x86_64-pc-windows-msvc build --release --workspace` (Rust 1.100.x).
Machines, names and other personal notes go in `CLAUDE.local.md` (git-ignored), never here;
the title is not named in this repository (AGENTS.md).

## Rules
- Every change must build with 0 warnings and 0 errors on stable (1.100.x) AND on the
  pinned toolchain in rust-toolchain.toml. Warnings get fixed, not silenced.
- Build and test the exact commit before pushing (`git status` clean first). Run
  `cargo test` for crates that test on this machine.
- Push to `main` of `eldavier888/vodka`; launchers pull from it.
- A push players can notice adds a version to `whats-new/` (`<VODKA version>.<ours>`), in
  every language there, in plain words without technical terms; say "experimental" for what
  nobody has tried. The program prints it once in the launcher's log (`whats_new.rs`); a
  test fails when a language is left behind.
- Merges with upstream or other forks: after resolving, grep the result for code that
  became unused (dead-code warnings after a merge often mean one side's fix was dropped).

## Our changes (keep them through merges)
- apps/larp/build.rs `runtimes()` + `profile_folder()`: downloads D3D12 Agility,
  DLSS, Streamline next to vodka.exe via scripts/get-runtimes.ps1 (Cargo 1.100 puts
  OUT_DIR one level deeper: find the `build` ancestor). On GTX 9/10 cards it also
  copies PascalVODKA's meshemu `d3d12.dll` + `meshemu\`. build_support/cards.rs picks the
  other downloads by card: FSR unless RTX 40/50, XeSS for Arc, SDL3 always.
  `VODKA_SKIP_RUNTIMES` skips it.
- apps/larp/src/main.rs `bundled_defaults()`: sets LARP_DLSS_PATH / LARP_FSR_PATH /
  LARP_SKIP_SHADOW_MESH=far from files beside the exe when unset.
  LARP_STREAM_BUDGET / LARP_CARD_BUDGET (MB) env fallbacks. With the GTX 10 patch
  (`d3d12.dll` + `meshemu\`, and DXGI's main card a GTX 9/10/TITAN X/V) beside the exe it
  also sets Run-Pascal.cmd's light settings (LARP_AMBIENT, LARP_AMBIENT_ASIDE,
  LARP_AMBIENT_LIVE, LARP_SKIP_PIPELINES). A patch left over for another card is left
  out: no settings, and System32's d3d12.dll is loaded first (`MeshPatch::LeftOver`).
- apps/larp/src/main.rs `default_console()`: without `--console`, LARP_CONSOLE=x|s, else
  by the card's memory (Series S under 12 GB; crates/larp-gpu/src/console.rs). Upstream
  defaults to Series X, and source-build runners pass no `--console`.
- crates/larp-core/src/logging.rs `coloured()`: colour codes only on a terminal.
- crates/larp-gpu/src/shader_replace.rs: replacement-shader folder lookup up two levels.
- Cargo profile: codegen-units=1, target-cpu=x86-64-v3.
- crates/larp-hle/src/settings.rs `NO_RT_DEFAULTS`: below ray-tracing tier 1.1 the
  title's rt_* shadow options and bvh_quality are put at their lowest unless
  settings.ini sets them.
- crates/larp-hle/src/settings/menu.rs `row_hidden` / `hidden`: F10 leaves out options
  nothing reads, RT options on GTX, and upscalers / generators / frame counts found
  unavailable at start.
- F9 overlay RAM row also shows PC memory used/total.
- crates/larp-gpu/src/list/thin.rs is upstream v0.7.2's, not v0.7.3's: the rewritten
  scheduler goes with the stutter of upstream #2301 (`thin_wait_ms` 35 to 50 in the hitch
  lines; its switches do not help). Take upstream's again when #2301 is fixed. Not proven
  in game here: compare "change from one to the next ... 95th percentile" in the log.
- apps/larp/build.rs stages the miss forms (`*.miss.dxil`, cards without ray tracing)
  beside the exe; the log must say `with_miss_form=5`.

- crates/larp-shader/src/emit/bitcode/opt/values.rs (`LARP_PLACE_VALUES`): on Radeon,
  one compute program (39f0e9aeb156a61c) no longer spills registers.
- crates/larp-shader/src/emit/mod.rs, Radeon defaults that differ from upstream's: RX 9000
  has fast math that keeps NaN (`FINITE_CHECKS`, upstream PR #1157); the five pixel programs
  that hang the card and the widened descriptor join are off (upstream PR #1632, there behind
  `LARP_KILLS_GO_ON=rdna-exclusions`).
- apps/larp/src/main.rs `bundled_defaults()`: GTX 9/10 (`d3d12.dll` beside the exe) also get
  `LARP_PROMOTE_BINDINGS=0`: the light stand-in finds its images in table entries, which
  promoted bindings move (on a GTX 1080 it failed on ~70% of frames: flashing light, black faces;
  not proven: the stand-in also skips frames by design, its log line now says why). Also
  `LARP_D3D12_DRED=hw` there, for the two early crashes seen on 0.7.3.6. Remove once known.
- crates/larp-gpu/src/intel.rs: Intel Arc under Windows, ported from larp #6591 (upstream has
  no Arc support on Windows). One flag, `larp_shader::emit::host_is_intel`, also drives the
  translator's forms and the replacements' `*.intel.dxil` (`LARP_COMMITTED_GUARD` in
  shaders/replace), which build.rs compiles only where the PC has an Arc or
  `VODKA_INTEL_SHADERS` is set. `LARP_ARC_FIXES=0` turns it off. Never run on an Arc by us.
  Left out: larp's allocator per list and list cut (its testers: 3 fps with, 20 to 25
  without), emulated barycentrics (A-series).
- Taken early from open upstream PRs: #2414, #2311, #2327, #2329, #2256, and for less CPU
  time #2258, #2239, #2229, #2037, #2057, #1616, #2469 (the second part of the v0.7.3
  stutter), #2478, #2473 (with `miss_layer` reading `Root::Inline`), #2453, #2454. Drop ours when
  upstream merges them.
- Taken alone from upstream v0.7.4: 17b0a51 (falling rain with promoted bindings, #2484) without
  its rain.rs (upstream's opt-in Rain Fix, not here) and without the `steady_out` lines of
  v0.7.4's PromotedStageCache. Its card copy barriers keep SYNC_ALL on the source; upstream
  narrowed them in 7e11294 (GPU time only, not taken).
- Also taken alone from v0.7.4 (0.7.3.9): a99e7d9's watch.rs stripe mask; from 24c529a only
  safecopy.rs (+1 line of fillclose.rs), xmem.rs, apu.rs (not apu/workers.rs), xma.rs (with
  `LARP_XMA_SIMD` in the manifest's runtime-only list) and audio.rs. Left out of 24c529a on
  purpose: host.rs/renderopt.rs (narrowed TARGET_VIEW_EPOCH, likely upstream #2862), draw.rs
  (PromotedStageCache), rt.rs, titleviews.rs, streaming and scheduling.
- crates/larp-loader/src/crash.rs `past_archive_end`: the int3 at larp-image+0x4ffd8b8
  (upstream #2825/#2877) is the title refusing to read past an archive's end: a damaged or
  incomplete game file, not memory (PR #1421 misreads file offsets as pointers). The crash
  line names the archive (dstorage registers names, `name_archives_with`).
- crates/larp-gpu/src/host.rs `typed_for_queue` (`LARP_LIST_TYPE_GUARD`, default on, 0.7.6.2, from
  recompdev/tequila 42e15181): a command list of another type than its queue's is left out of
  `ExecuteCommandLists` with a logged, counted error instead of removing the device (0x887A0001, seen
  there with async compute on, our default). `crate::optimization()` in lib.rs is its default-on switch.
- crates/larp-gpu/src/list/thin.rs `BACKS_MOST` = 128 a type (0.7.6.3, from null-pointer-it/vodka-gtx10
  f95e68bb): v0.7.2 cut it to 48; busy frames then dropped ~60 back lists a frame and made new ones, each
  `CreateCommandList1` holding the device lock the translators wait on.
- crates/larp-gpu/src/list.rs `transient_copy_buffer` (0.7.6.4, larp PR #5404 by snakeed, via m0rsec/vodka-amd
  02d17934): a buffer a copy goes through is placed in `crate::heaps`' reused 128 MiB heaps, else committed as before.
- crates/larp-gpu/src/host.rs `frame_times_out` (`LARP_FRAME_TIMES=<file>`, from recompdev/tequila 827511da):
  appends every present-to-present time (microseconds) per report interval, for true 1% lows in A/B runs.
- crates/larp-gpu/src/draw.rs `raw_srv_reinterpret()` (`LARP_RAW_SRV_REINTERPRET`, default on = upstream's):
  `LARP_RAW_SRV_REINTERPRET=0` drops 17b0a51's raw-SRV reinterpretation (shape 10 bound raw), as
  recompdev/tequila 688db7c6 did. A test switch for the mirror faults of #2862; keep it until that is settled.
- From other forks (2026-12-16 scan of other VODKA forks): also
  0.7.6.5 FSR pre-exposure 1.0 when invalid (PKMNPlatin 90229ef7) and 0.7.6.6 meshemu lean remake
  (vodka-gtx10 b2376f44). Not taken: vodka-gtx10's tree-leaf replacement (ea34d03d, would also turn it
  back on for RTX). The ray-query miss fix (vodka-rdna 18c57226) is on cloud-dev (LARP_RQ_MISS_GUARD).

- cloud-dev (Run 3, Dec 17-18; not on main until David plays it): upstream PR stack and
  fork ports. Fixes for crashes, the picture, sound and input are on unless =0 (owner, Dec 19:
  "we shouldn't have to start with specific launch options"): LARP_PSO_FIRST_BIND_LOCK,
  LARP_FRAME_BATCH_RECOVERY, LARP_KIND_LOOKUP_GUARD, LARP_DLSSG_OFF_HOLD, LARP_AUDIO_ADAPTIVE,
  LARP_NEAR_UNWIND, LARP_MOUSE_BATCH, LARP_RR_SKIP_REFUSED, LARP_MIRROR_CURRENT. Speed experiments
  stay opt-in (=1): LARP_XMEM_SMALL_ARENA, LARP_FENCE_PATHS, LARP_SKIP_CLWB; LARP_RAIN_BARRIERS=0. Also: setup
  block and 'session:' line in the log, LARP_BENCH, `vodka report`, three backup versions per save,
  the one-time NVIDIA profile prompt (LARP_NVPROFILE_PROMPT=0), the updater on this repository,
  and the GTX 10 lamp-shadow miss forms (pascal-lamp-shadows, experimental).
  Also on cloud-dev: PascalVODKA da2d8a6 (FSR native at the whole output) and 4b45fe8/689f049 (the
  GTX ambient stand-in finds promoted views), and the parallel cloud-dev-thread's non-duplicate commits.
  Upstream v0.7.7/v0.8.0 not merged (crash reports on its tracker since 12-16). The plan's log
  (docs/vodka-cloud-plan, not in git) says per item what was done, left out, and why.
  Run 4 (Dec 19), also cloud-dev only: upstream v0.8.0 fixes taken alone (8824de09 zlib retry
  without the file cache, 0ed001f0, e4cf5402, 8f400a64, 65c272da, 9d732b47 game window for the
  swap chain, 9eaebdc8 oversized dispatches split, c21b51c3 pager slots resting while storage
  writes them). Ray-query hit reads guarded on every card as upstream v0.8.0 does: LARP_RQ_MISS_GUARD
  now on unless =0, and the replacements' LARP_COMMITTED_GUARD branches are the only form (the
  word stays for the three .unshared.hlsli Intel shaders). Also on unless =0: LARP_VRAM_SQUEEZE (upstream
  7132b81 + tequila f4227ff1; its parts go by card memory or being over budget),
  LARP_DLSS_MASK_COMBINE (tequila 531b151b), LARP_ULTRA_HOLDS (vodka-rdna c36dd0f9; each hold
  has its own lift). On: vodka-rdna 64ecb2a4 record pool (LARP_RECORD_POOL=0
  off), bee70e65 comparison samplers, tequila 94cd1781 (frame generation paused under F10).
  Not taken: 41441a0 (its fixes are for f6426ea6's copy slabs and a88725f8's RT slabs, not here),
  upstream's DRED trio (needs v0.7.7's frame warp), tequila b96613af (its card_pool), PKMN f1cc3f8b
  (our user-data loop already handles the promoted shifts).
## Checking shaders without the game or the card
- `vodka.exe translate <game>\shaders.rpf --validate` (about 1 min) and `--pipelines`
  (7 min, this PC's card). `--list` with `LARP_EMIT_DUMP=<folder>` writes every shader, to
  compare two builds byte for byte: run both and look only at what should change.
- `LARP_HOST_AMD=1 LARP_HOST_MAX_WAVE=64` translates as on a Radeon; AMD's Radeon GPU
  Analyzer (`rga -s dx12 --offline -c gfx1100|gfx1201`) then shows registers and scratch
  memory. It has no RX 6000 target. `LARP_HOST_RX_9000=1` with it: an RX 9070.
  `LARP_HOST_NVIDIA=1 LARP_HOST_MAX_WAVE=32`: GeForce; with `LARP_RT_MISS=1`: a GTX 10.
  `LARP_HOST_INTEL=1 LARP_HOST_MAX_WAVE=32`: an Arc (build with `VODKA_INTEL_SHADERS=1`).
- Set `LARP_CACHE_DIR` and `LARP_DATA_DIR` to temporary folders for all of these.

## Where things are
- Settings: `%LOCALAPPDATA%\larp\data\7952987A\settings.ini` ([picture], [untested]).
- Game log: the launcher's run output; key lines: `card memory summary`
  (card_mb vs budget_mb: over budget = stutter, missing textures), `dlssfg`,
  `settings       the title's first settings apply`, `host ray tracing`.
- F10 settings menu, F9 performance overlay.

## Known open items
- Candidate ports from LarpCity (no shared history, port by hand, one at a time,
  test each): load pipelines kept warm, mips made ahead of the drain, draw-distance
  setting (#6574). From vodka-rdna: adaptive DirectStorage staging, sharded
  texture-event pool, direct upload heap.
- Checked 2026-12-14, left out on purpose: alias pool sharing on 12 GB cards (larp #6272,
  upstream PR #1265). Saves 1.5 to 2.5 GB but draws purple fringes at water (upstream
  #322); `LARP_ALIAS_SHARE=1` turns it on. Look again when #322 is fixed.
- Checked 2026-12-14, nothing to port: RT build range bound (#6369; ours is
  `build_write_size` + `capacity`), PSO retries after device loss (#4682), per-list draw
  counts (#6453; ours are sharded). pager small-page budget
  (#6584), shader ISA rounding (#2095). Ported: D3D12 refused-call guards (#6533), alias
  views after a hidden write (#6697), file reads into the fed heap (#6653), console lines
  that cannot be written (#2755), own upscaler past two thirds
  (#6755, here only above 1920x1080: PascalVODKA measured 1/1 working at 1080p).
- PascalVODKA (CheatoOfficial/pascalvodka) merged through 0.8.2 (e4ad4355), which had
  no code to take; check it as well as upstream before each push.
- Merged through upstream v0.7.6 (0f331e0) on `main` (2026-12-16, at the owner's request,
  before any play: type-checked in the cloud only; the main before it is branch
  `main-backup-2026-12-16`); check upstream for newer commits, and its issue tracker for
  regressions, before merging a release made the same day (v0.7.2 drew black squares on
  RTX 40 cards). Where this merge differs from upstream v0.7.6, on purpose:
  - list/thin.rs stays v0.7.2's (adapted to `Recorded` / `recording()` / `Mutex<Front>`);
    upstream's `ChunkCounts` and `execute_indirect_back` (its thin.rs only) are left out:
    ours replays through the list's own functions, which count draws themselves.
  - Lighting / phase 11 split recording opt-in (`LARP_LIGHTING_SPLIT=1`, `LARP_P11_SPLIT=1`;
    upstream PR #2751): its parts race on the title's lighting globals (PR #2784), stripes
    and blocks in #2676/#2704/#2747, likely the mirrors and shadows of #2862/#2690.
  - Critical-path priority boost off unless `LARP_SUBRENDER_BOOST_PRIORITY` is set.
  - `LARP_PROMOTED_STAGE_CACHE` opt-in (suspect for #2862).
  - pager.rs refusals wait up to 1 ms on the free signal again (v0.7.3), not yield-only:
    late-session busy loop at 90-100% CPU (#2898, #3019).
  - texevents.rs stays v0.7.3's (v0.7.4's workers block on the frame's drain under
    upload pressure); mips workers are only named, not moved to background cores.
  - Card copy barriers: SYNC_DRAW on the destination (7e11294), SYNC_ALL on the source;
    v0.7.6's test that forbids SYNC_ALL there (bc03b22) gives way to ours.
  - list/stream.rs: what v0.7.6's other files need from its thin.rs: `WorkerSlot` and
    `pack_owner`/`unpack_owner` (pipeline workers' priority inheritance, 19c68e6). Its
    streaming-pressure shedding (`LARP_THIN_STREAM_YIELD`, off by default there) lives in its
    thin.rs scheduler, so `set_stream_topology`, `update_dstorage_pressure` (always false:
    also no urgent DirectStorage reader boost) and `DetileQueued` do nothing here.
  - draw.rs keeps #2469's CBV cache across `indirect_epoch` (checked again in `cached_cbv`);
    v0.7.6's `const_raw_srv` slots are dropped at each new epoch (not checked again).
  - pipeline/make.rs: `LARP_ASYNC_MESH` (GTX 10) is checked before v0.7.6's `wait_until_ready`.
  - crash.rs: v0.7.6's lock-free report plus `past_archive_end` (allocates; that int3 only).
  - logging.rs: v0.7.6's queued logger, colour codes only on a terminal (`coloured()`).
  - descriptor/stage.rs: v0.7.6's `clear_answer` replaces our early port of #2414.
  - Taken as upstream, though it costs speed here: Series S Auto upscaling = Quality
    (8792e78); `default_console()` gives Series S to every card under 12 GB (GTX 9/10).
  - rt.rs: upstream's single-pass heap_structures replaces our early heap_title_filter.

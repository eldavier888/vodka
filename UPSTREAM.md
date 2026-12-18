# Tracking upstream VODKA

This fork (eldavier888/vodka) is PascalVODKA (GTX 10 support, itself based on VODKA v0.7.0, `ad61e457`)
plus our own changes, merged through upstream VODKA v0.7.6. The repository keeps upstream's full history,
so new upstream commits merge normally.

## Remotes

| Remote | Repository | Use |
|---|---|---|
| `origin` | [eldavier888/vodka](https://github.com/eldavier888/vodka) | this fork; push here |
| `upstream` | [skuza-oss/vodka](https://github.com/skuza-oss/vodka) | read-only; fetch and merge |
| `pascal` | [CheatoOfficial/pascalvodka](https://github.com/CheatoOfficial/pascalvodka) | GTX 10 port; read-only, check it too before a push |

## Branches

- **`main`** — what the launchers build: upstream plus the GTX 10 port and our fixes. Pushes go to `origin/main`.
- Work that nobody has played yet goes on its own branch (`cloud-dev`, `cloud-dev-thread`) and is merged after a play test.
- `upstream/main` is the pristine upstream to diff against (there is no `vodka-main` branch here).

## Check for a new upstream

```powershell
git fetch upstream --tags
git log --oneline main..upstream/main
gh release list -R skuza-oss/vodka
```

A scheduled workflow (`.github/workflows/upstream-watch.yml`) also runs every Monday and opens an
issue titled `Upstream VODKA vX.Y.Z is out` when a tag newer than the version in
`launcher/src-tauri/Cargo.toml` appears. Run it on demand from **Actions → upstream-watch → Run workflow**.

## Merge a new upstream release

```powershell
git switch main
git fetch upstream --tags
git merge upstream/main
```

Conflict hotspots (our additions, not upstream's):

| File | What lives there |
|---|---|
| `crates/larp-gpu/src/draw.rs` | meshemu hooks, ambient stand-in, shadow skip |
| `crates/larp-gpu/src/host.rs` | hitch logger, `LARP_AGILITY` runtime choice, present path |
| `crates/larp-gpu/src/pipeline/make.rs` | async mesh, `LARP_LEAVE_OUT`, GTX 10 hang skips |
| `crates/larp-gpu/src/dlssfg.rs` | MVFG generator, `LARP_FG_TURN_RESET` |
| `crates/larp-gpu/src/meshemu.rs` | the mesh-shader emulation itself |
| `apps/larp/src/agility.rs` | Windows D3D12 vs Agility SDK selection |
| `launcher/src-tauri/src/updater.rs` | update source (this fork's releases, not upstream's) |
| `launcher/src/locales` | our rows (`exposure`, `mvfg`) in all 13 locales |

Rules of thumb:

1. Take upstream's side for VODKA's own code unless the hunk is one of ours above.
2. Re-apply our call sites by hand inside upstream's functions, not the other way round.
3. Keep `LARP_*` switch names stable: users' `Run-Tuned.cmd` depends on them.

## After merging

1. `cargo check --release -p larp` (a full `scripts/build-release.ps1` also works).
2. Bump the version in **all seven** places together (`launcher/tests/versions.test.mjs` fails on a
   mismatch, on Linux too; the release script also refuses one):
   - `launcher/src-tauri/Cargo.toml` and `launcher/src-tauri/Cargo.lock` (`larp-launcher`)
   - `launcher/src-tauri/tauri.conf.json`
   - `launcher/package.json`
   - `CHANGELOG.md` (`## x.y.z` heading)
   - `apps/larp/Cargo.toml` and the root `Cargo.lock` (`larp`): `whats_new.rs` ties the notes to it
   Every `whats-new/*.md` then starts with `## x.y.z` or `## x.y.z.<ours>`, the same in all languages.
3. Build, test on a GTX 10 card (the GTX 1080), and update the measured table in `README.md` if the numbers move.

## About the GitHub fork badge

GitHub cannot mark an existing repository as a fork. Tracking is done with the `upstream` remote
and the watcher issue. A true fork network entry would require creating the
fork on GitHub first and pushing this history into it.

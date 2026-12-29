# Wild Leonida

A single-player encounter director for PengVIn on Linux. **The native mod is a read-only probe, not a playable encounter yet.** The three encounter families run only in the simulator.

| Component | What it does |
| --- | --- |
| `crates/wild-leonida` | Disabled-by-default native plugin. Logs initialization, readiness changes and shutdown. **Shift+F8** records a candidate site on demand. No spawns, save changes, network or model. |
| `crates/director-core` | SDK-independent Rust rules, seeded selection, one reserved encounter at a time, staged creation and cleanup in a simulated world. |
| `crates/director-sim` | Runs synthetic 30-minute drives and checks resource ownership, limits and lifecycle transitions. |

## Run locally

Tested with Rust/Cargo 1.98.1. The first fetch needs Git/registry access; the tests and simulation then run offline without a game installation or Ollama.

```sh
cargo fetch --locked
cargo test --workspace --locked --offline
cargo run --locked --offline -p director-sim -- --scenario rural-drive --seed 42
cargo run --locked --offline -p director-sim -- --batch 1000 --output target/report.json
```

A single run includes a timestamped trace. Batches use consecutive seeds (default 42) and report aggregate counts, activation spacing, quiet samples, peak resources and violations. Detected violations cause a nonzero exit. Try `--scenario staging-failure` to fail the second entity creation, or `--scenario no-sites` to remove all sites.

Copy [config/defaults.toml](config/defaults.toml) and pass `--config path/to/copy.toml` to tune pacing, resource caps and relative weights. Zero both hostile weights for peaceful drives. The 180–480 s target is between **selection attempts**, not guaranteed activation spacing: staging, unsafe periods and a weighted no-event outcome affect the actual gaps. These settings don't control the plugin.

## Playtest the probe

With the title closed, run this from a desktop terminal on the [tested PengVIn installation](docs/capabilities.md):

```sh
python3 scripts/playtest.py --run
```

The runner builds the plugin, backs up the selected profile's saves, launches on disposable copies, checks the logs and handles a second disabled launch. No launcher changes are needed. See the [manual steps](docs/playtest.md) for what to do in the first window. Omit `--run` to prepare and check both launch plans without opening the game.

## Build the probe separately

For Linux x86-64, targeting PengVIn 0.3.3 / ABI 1.9. Install the pinned SDK command locally once (repeat after `cargo clean`):

```sh
cargo install --locked --root "$PWD/target/tools" \
  --git https://seed.radicle.garden/zxHwvJLY7bLvyEcEKrSHoU3uhKys.git \
  --rev e85a62d867de9e5746edcaed6db9fc3126f6d991 cargo-pengvin
export PATH="$PWD/target/tools/bin:$PATH"
cargo pengvin check -p wild-leonida
```

This builds and checks `target/pengvin/wild-leonida/` without installing it into PengVIn. The compiled library passed PengVIn's offline loader check. **In-game load and shutdown are still unverified.**

See the [capability matrix](docs/capabilities.md) and [engineering log](docs/decisions.md) for the exact revisions, offline results and next integration gate.

## Development workflow

Work on `develop`. Use small, focused Git commits to track completed work. Run the relevant checks, review `git diff --cached`, and describe the change and its verification in the commit. Record milestone results and unresolved questions in the [engineering log](docs/decisions.md).

Periodically push completed commits to GitHub's `develop` branch with `git push origin develop`, especially after a tested milestone and before handing off. Verify the push with `git status -sb`. Do not push directly to `main` or force-push shared history. Keep local playtest logs, saves, binaries and game files out of Git.

## Licensing

No project distribution license has been selected. The mod includes the [MIT notice](crates/wild-leonida/LICENSE-pengvin-mod) for `pengvin-mod` and `pengvin-kit`. See the [plugin README](crates/wild-leonida/README.md) for SDK data attribution.

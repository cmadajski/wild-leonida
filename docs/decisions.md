# Engineering log

Follow the [Git workflow](../README.md#development-workflow): commit each completed unit of work, reference its commit when recording results here, and periodically push tested checkpoints to `origin/develop` on GitHub.

## 2026-12-28 — bootstrap (`595ccd2`)

- **M0:** checked the installed revision instead of assuming the handoff's 0.3.2 snapshot. The [capability log](capabilities.md) records the ABI comparison. Keep the Rust plugin separate from the director: a readiness callback is not enough to authorize a live encounter. Use the SDK entry macro and host logging only. No modifications to the runtime, live mods, saves or launcher settings.
- **M0 verification:** the SDK CLI initially needed uncached build dependencies. After fetching, `cargo pengvin check -p wild-leonida` passed (including formatting, Clippy, mock-title test, release library and manifest validation). `nm -D --defined-only` confirmed `pengvin_mod_entry`. The mock drives readiness through loading and invokes shutdown on drop. `cargo pengvin install --mods "$PWD/target/playtest-mods"` staged a byte-identical package in the repo and reported it off. Real host lifecycle and frame timings remain [untested](playtest.md).
- **M1 prototype:** one observation per simulated second. Gate on positive readiness/free roam and supported families, reject stale samples, penalize the last family/site, and reserve at most one plan. The simulator stages one fake resource per sample and rechecks eligibility and the deadline before each creation. Cleanup consumes the reservation and releases only its session-scoped IDs. Synthetic sites are not game coordinates.
- **Offline verification:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --locked --offline --workspace` passed. For `--seed 42 --batch 1000` with the initial defaults, two rural-drive JSON reports compared byte-for-byte equal. These counts are for simulated sessions, not gameplay or engine leak tests.

| Scenario | Reservations | Activations | Observations | Detected violations |
|---|---:|---:|---|---:|
| `rural-drive` | 3,765 | 3,700 | 1,886 discoveries, 1,116 patrols, 698 rival groups; peak 6 NPCs, 1 vehicle, 1 object (per-category maxima). | 0 |
| `staging-failure` | 4,202 | 0 | 4,155 injected creation failures, 47 earlier invalidations. | 0 |
| `no-sites` | 0 | 0 | No resources created. | 0 |

## 2026-12-28 — optional site survey (`e36b210`)

Probe 0.1.1 uses the same pinned SDK's `pengvin-kit` wrappers. **Shift+F8** requests one script-thread measurement of player position, heading and ground height. No location polling or automatic retries. The local log records a candidate, not a spawn authorization.

Workspace tests (13), formatting, strict Clippy and `cargo pengvin check -p wild-leonida` passed. The SDK mock covered an unchanged world, wrong key, loading, transition, death, vehicle, swimming and missing/non-finite data. The refreshed package in `target/playtest-mods/` matches the SDK build and starts disabled. No in-game verification yet.

## 2026-12-29 — isolated playtest runner (`0866860`)

- Replaced manual mod-folder switching with verified per-run overrides. Fresh private copies of the selected config and saves keep progression separate. New log directories prevent stale success signals. The bounded, muted second launch tests only that disabling suppresses loading.
- `python3 scripts/playtest.py --host` passed both plans and loaded the release `.so` using the installed revision's offline loader. Observed initialization, synthetic `player_ready=true script_thread=true`, shutdown, and no active mods or probe log in the disabled control. Compared the backup to the original config and saves: identical. No game launched.
- 13 Rust tests, 5 Python runner tests, strict workspace Clippy, formatting and SDK checks passed. The Python tests simulate game launches, including ignored overrides and missing/invalid evidence. Real launch records, the disabled frame limit and manual observations are not yet verified.

**Next gate:** run the [isolated playtest](playtest.md), then establish a manually surveyed site and a creation/release pair that returns a verifiable owned handle. The current host spawn event cannot establish that ownership. Do not connect the synchronous mock to the game: streaming, cancellation and cleanup need script-thread acknowledgments. Automatic free-roam detection, real snapshot replay, intensity decay and model experiments remain future work.

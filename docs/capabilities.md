# Capability log — initial setup

## Local evidence (2026-12-28)

- Fedora 45, Linux `7.3.8-300.fc45.x86_64`, Hyprland, Ryzen 7 9700X (8C/16T), 32,411,512 KiB usable RAM. Radeon RX 7800 XT (prior PengVIn run diagnostics), kernel `amdgpu`, system `mesa-vulkan-drivers-26.3.2-2.fc45` and `vulkan-loader-1.4.363.0-1.fc45`. The driver used by a future launch must be checked separately.
- **Host H:** `~/.local/share/PengVIn/current` → `versions/868b0c824a88-b5cd264d`, `channel` main, `source/` Git HEAD `868b0c824a88fde6517187d9b02a0397a2e3ffbc`, workspace **0.3.3**, `crates/pengvin-mod/src/lib.rs` **ABI 1.9**. Use `current/source`, not the older `build/` or separate `~/Code/PengVIn` checkout.
- Game directory: the `game` setting in `~/.config/PengVIn/config.toml` (machine-specific). `appxmanifest.xml`: **1.0.2.1**. Executable SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. Existing mods and prior run settings: `~/.local/share/PengVIn/mods`. Confirm the selected profile's folder in the launcher before testing.
- **SDK S:** standalone `e85a62d867de9e5746edcaed6db9fc3126f6d991` (`PENGVIN_COMMIT` = `b331715725fa841c15bcb561b64885b8f3460466`). Despite its `pengvin-mod` package version **0.3.2**, `diff -qr` against H's crate found only `Cargo.toml` differs. Rust sources, C header and MIT notice match. Pin the SDK revision, not a moving branch. Recheck this comparison after an update.
- Rust/Cargo 1.98.1 (also installed: 1.100.1), rustfmt, Clippy, Git 2.56.1. `cargo-pengvin` was not on PATH. Built SDK S's CLI 0.1.0 locally; inspected `new`, `check`, `build`, `install` and `native` help. `guide` contains S's docs. No global install needed.
- Loopback Ollama 0.33.3 listed `qwen3.5:4b` (`2a654d98e6fb`). No inference requested. S `docs/services.md` describes isolated networking and explicit network permission; leave the plugin offline.

## Playtest automation (2026-12-29)

- **Verified offline:** `scripts/playtest.py --host` (commit `0866860`) built against H's `crates/pengvin-runtime`. `mods::load_offline` loaded the checked package with `HostServices::noop()`, dispatched a synthetic ready tick and shut down cleanly. With the override off, the active mod list was empty and no probe log was created. This loader does not write `.last-load` or map a live title.
- **Verified dry-run:** H's `run --dry-run --json` resolved the copied config/profile, `paths.saves`, `paths.logs`, `title.mods` and the disabled run's `dev.present_limit` and `audio.mute` overrides. No launcher profile edit required. H `apps/pengvin/src/run/{mod,session,lock}.rs` defines settings, launch records and the exclusive run lock.
- **Source only:** H `crates/pengvin-runtime/src/mods/{mod,last_load}.rs` appends per-mod logs; an empty load order bypasses `.last-load`. Use fresh directories per launch. H `crates/pengvin-gpu/src/d3d12x/backend.rs::stop_at_present_limit` exits immediately; use only on the disabled control. The enabled run must take the normal `finish_play` shutdown path in H `apps/pengvin/src/title.rs`.

## Capability matrix

**Verified in-game: none for this project.** Present = present in SDK/source but untested in-game; unknown = unavailable or not yet established. Source references use H/S above. Native names from S's `cargo pengvin native` catalog are leads, **not** verified signatures.

| Area | Status | Evidence and limit |
|---|---|---|
| Lifecycle, logging | Present | S `pengvin-mod/src/lib.rs`: `declare_mod!` checks ABI/table size and guards callbacks against panics. Init on loader, tick on script thread, shutdown before host invalidation. H `mods/mods.md`: asynchronous per-mod logs, no hot unload. Disable applies next launch. |
| Readiness | Present | H `crates/pengvin-runtime/src/script_hook.rs` passes `ped != 0` to `mods::tick`; `mods/mod.rs::run_tick` supplies elapsed seconds. This is not free-roam approval. The idle probe reads only this flag and host metadata. |
| Loading, pause, cutscenes | Present | S lists `DLC::GET_IS_LOADING_SCREEN_ACTIVE`, `MISC::_GET_PAUSE_STATE_FLAGS`, `ANIMSCENE::_IS_CUTSCENE_PLAYING`. S `pengvin-kit/src/game.rs` wraps fade and character switch. Semantics not validated. |
| Mission, scripted activity, safe free roam | Unknown | A mission flag setter is not a reliable getter. No live director, even when ready. |
| Player, travel, time | Present | S `pengvin-kit/src/game.rs`: `player`, `position`, `vehicle`, `is_on_foot`, `is_swimming`, `is_dead`, `clock`, `weather`. Refresh on script thread only; no stored handles. |
| Manual site survey | Present | S `pengvin-kit/src/{hotkeys,game}.rs` and H `mods/mod.rs::run_tick`: actions dispatch before tick. On **Shift+F8**, the probe uses that tick's readiness, checks for transitions and a live player on foot, then reads position, heading and `ground_below`. Mock tests only. Boolean queries can return false when unavailable; this is not a placement or mission check. |
| Nearby entities, validity, streaming | Present | S `exists`; H `mods/villain-wear/src/{ambient,model_swap}.rs` use nearby queries and model loading. Managed buffers and exact validity/ownership checks not verified. No scans. |
| Creation, tasks, relationships | Present | S catalog includes `OBJECT::CREATE_OBJECT`, `TASK::TASK_COMBAT_PED`, `PED::SET_RELATIONSHIP_BETWEEN_GROUPS`, `VEHICLE::DELETE_VEHICLE`. H `script_hook.rs` emits `pengvin:spawn_vehicle_result` with `ok` or an error, not an owned handle. Do not use it for a reversible encounter. |
| Ground, collision, visibility, navigation | Present | S `ground_below`, `camera_position`; catalog `ENTITY::HAS_COLLISION_LOADED_AROUND_POSITION`, `ENTITY::IS_ENTITY_ON_SCREEN`, `PATH::NAVMESH_REQUEST_PATH`. No surveyed sites yet. Visibility of an entity is not a pre-spawn test. |
| Safe placement, ownership and release | Unknown | Must validate both creation and cleanup of only our own resources across death, load, cancellation and departure. No spawning or hostile groups for now. |
| Controls, UI, events, settings | Present | S `docs/api.md`, `docs/life.md`: `actions`, `config`, `toast`, `events`, overlay. Register in init/register. Never invoke natives from overlay, input, workers or shutdown. |
| Saves | Present | S `docs/services.md`: save blobs and watchers; intentionally unused. No live encounter restoration. |

Community references inspected, not copied: cached `pengvin-community-mods` `0cad0bdf02c01bf7dbf81615da045a250780797f`, `speedometer` 1.0.0 (readiness and vehicle fallback), `mimi-police` 0.6.0 (per-frame state), both GPL-3.0-or-later per their manifests.

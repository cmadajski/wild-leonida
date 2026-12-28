# M0: first in-game check (pending)

Use a separate single-player test profile, back up your saves and use a spare save. The probe only reads host metadata and callback flags. There should be no new gameplay, UI or prompts.

1. With the game closed, note the current Launcher → Mods folder. Build as in the [README](../README.md). From the repo root, stage the disabled package in a dedicated folder, **not** the usual mods folder:

   ```sh
   export PATH="$PWD/target/tools/bin:$PATH"
   mkdir -p target/playtest-mods
   cargo pengvin install -p wild-leonida --mods "$PWD/target/playtest-mods"
   ```

2. In Launcher → Mods select that `target/playtest-mods` folder. Check that Wild Leonida is the only mod and starts off. Enable it and start a normal session (not a benchmark).
3. Load the spare save, enter free roam, pause/resume and exit normally. Look in `target/playtest-mods/.pengvin/logs/wild-leonida.log` for `initialized: observation only`, a `tick` with `player_ready=true script_thread=true`, then `shutdown`. Readiness changes are throttled to one log per two seconds. Initial `false` may never appear, and pausing need not change this flag.
4. Disable it in Launcher → Mods, restart and confirm the probe no longer starts. Toggles take effect **next launch**, not by hot unload. If it refuses to load, check the launcher's reason and `.last-load` in the test folder if present.
5. With the game closed, restore the original Mods folder. To uninstall, remove only `target/playtest-mods/wild-leonida/` and optionally this probe's log. Do not remove shared `.pengvin` files or saves. Restore the folder before `cargo clean`, which removes `target/`.

Please report the runtime version, those three log lines (or what's missing), and any unexpected behavior, including after disabling. No save files or full logs needed. This check is not evidence of safe placement or mission detection.

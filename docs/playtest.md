# First in-game check

**Status:** offline loader passed; interactive verification pending. This is a read-only probe, not a live encounter.

## What you need to do

Close any running title. From the repository root in your desktop session, run:

```sh
python3 scripts/playtest.py --run
```

1. In the first window, load a save and enter single-player free roam. Pause and resume. Check that travel and controls feel normal.
2. **Optional roadside survey:** stand on foot on a level shoulder away from traffic, facing along the road. Press **Shift+F8** once. Expect a brief confirmation or a reason for skipping, **not** a spawn.
3. Exit normally through **Exit Game**. Leave the terminal running. A second, muted launch checks that the probe stays disabled and closes itself after 120 presented frames. Don't interact with that window.

Tell the developer whether you saw anything unexpected and whether you tried the survey. The script checks the logs itself. If it stops, give the error or the printed session path. Don't send backup files or entire run logs.

## What the runner handles

- Checks the pinned PengVIn build, runs workspace tests and `cargo pengvin check`, and verifies the package defaults to disabled with networking off. It installs the pinned CLI in `target/tools` if missing. The first dependency fetch may need network access.
- Uses `pengvin run --dry-run --json` to discover the launcher's selected profile and saves. With the normal run lock held, copies the config and saves to a private backup. A running title, missing saves or linked files stop preparation.
- Creates fresh copies of the backup for each launch, with **only Wild Leonida** in a new mods folder. Uses `--config`, `--profile`, `--set` and a private `XDG_STATE_HOME`. Checks the resolved paths before starting. No launcher folder switch or manual restore is needed. Test progress is discarded. Normal installed drivers and shader caches are still used.
- Confirms a successful enabled run, the host's `.last-load` entry, initialization, a player-ready script-thread tick and orderly shutdown. Collects survey lines if present. Readiness is not proof of free roam. There is no requirement for a `false` tick during pause.
- Checks that the disabled run reached its frame limit without a mod load record, native mod load or probe log. Only this control uses the runtime's early exit; it cannot prove clean mod shutdown.
- Removes disposable test files, including the test installation. Backups and evidence stay **outside Git** in `${XDG_STATE_HOME:-$HOME/.local/state}/wild-leonida/playtests/<session>/`. The terminal prints the location. Successful checks write `report.json`; the `enabled/` and `disabled/` folders hold diagnostic evidence. Keep `backup/` private. Each invocation creates a separate folder; remove only unwanted playtest sessions after reviewing them.

## Checks without opening the game

Requires Linux, Python 3.11+, Rust/Cargo, a configured PengVIn 0.3.3 installation matching [the tested revision](capabilities.md) and an existing save folder. The tool refuses other builds pending review.

```sh
python3 scripts/playtest.py         # build, back up, and dry-run both isolated plans
python3 scripts/playtest.py --host  # also load the actual .so with the host's offline loader
python3 -m unittest discover -s scripts  # runner tests with temporary fixtures only
```

`--host` builds a local helper against the installed `current/source` with that source's Rust toolchain and cached Cargo dependencies, without downloading anything for the helper. Its first build can use about 4 GiB under `target/playtest-host`. The loader uses a **synthetic ready tick**, not a running game. The helper is optional and not part of `--run` or the mod package.

If you previously switched the Launcher → Mods folder manually to `target/playtest-mods/`, restore your usual selection once before using the runner or cleaning the build. The runner does not edit or remove that older folder.

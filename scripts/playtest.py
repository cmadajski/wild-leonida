#!/usr/bin/env python3
"""Check the probe with a disposable PengVIn profile. Only --run opens the game."""

import argparse
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"
MOD = "wild-leonida"
LIBRARY = "libwild_leonida.so"
HOST = "868b0c824a88fde6517187d9b02a0397a2e3ffbc"
OFF_FRAMES = 120


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def xdg(name, fallback):
    base = Path(os.environ.get(name, ""))
    return base if base.is_absolute() else Path.home() / fallback


def output(*command, env=None):
    return subprocess.check_output(command, text=True, env=env).strip()


def build():
    tools = TARGET / "tools"
    cli = tools / "bin/cargo-pengvin"
    env = dict(os.environ, PATH=f"{cli.parent}:{os.environ['PATH']}", CARGO_TARGET_DIR=str(TARGET))
    if not cli.exists():
        manifest = tomllib.loads((ROOT / "crates" / MOD / "Cargo.toml").read_text())
        sdk = manifest["dependencies"]["pengvin-kit"]
        subprocess.run(["cargo", "install", "--locked", "--root", tools, "--git", sdk["git"],
                        "--rev", sdk["rev"], "cargo-pengvin"], check=True, cwd=ROOT)
    subprocess.run(["cargo", "test", "--workspace", "--locked"], check=True, cwd=ROOT, env=env)
    subprocess.run(["cargo", "pengvin", "check", "-p", MOD], check=True, cwd=ROOT, env=env)
    package = TARGET / "pengvin" / MOD
    manifest = tomllib.loads((package / "mod.toml").read_text())
    require(manifest.get("enabled") is False and manifest.get("network") is False,
            "Expected an opt-in, offline probe")
    require(manifest["library"] == LIBRARY and (package / LIBRARY).is_file(), "Missing probe library")
    return package


def build_host(source):
    # Keep the local, GPL host and its toolchain out of the mod's Cargo workspace.
    folder = TARGET / "playtest-host"
    folder.mkdir(exist_ok=True)
    toolchain = tomllib.loads((source / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    runtime = json.dumps(str(source / "crates/pengvin-runtime"))
    (folder / "Cargo.toml").write_text(f'''[workspace]
[package]
name = "offline-host"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "offline-host"
path = "../../scripts/offline_host.rs"
[dependencies]
pengvin-runtime = {{ path = {runtime} }}
[profile.dev]
debug = 0
incremental = false
''')
    shutil.copyfile(source / "Cargo.lock", folder / "Cargo.lock")
    log = folder / "build.log"
    with log.open("w") as out:
        result = subprocess.run(["cargo", f"+{toolchain}", "build", "--offline", "-j4",
                                 "--target-dir", folder / "target"], cwd=folder, stderr=out)
    require(result.returncode == 0, f"Offline loader build failed; see {log}")
    return folder / "target/debug/offline-host"


def resolve(command, env=None):
    plan = json.loads(output(*command, "--dry-run", "--json", env=env))
    require(not plan["problems"] and plan["command"], "PengVIn rejected the launch plan")
    config = plan["config"]
    return config, {entry["key"]: entry["value"] for entry in config["entries"]}


def copy_tree(source, destination):
    # Never follow a link back into a real save or a different mod package.
    require(source.is_dir() and not source.is_symlink(), f"Expected a real directory: {source}")
    require(not destination.resolve().is_relative_to(source.resolve()), "Overlapping playtest paths")
    require(not any(p.is_symlink() for p in source.rglob("*")), f"Unexpected link in {source}")
    shutil.copytree(source, destination, symlinks=True)


def snapshot(config, settings, backup):
    saves = Path(settings["paths.saves"])
    require(config["found"] and Path(config["file"]).is_file(), "Configure PengVIn first")
    require(saves.is_absolute() and any(saves.iterdir()), "No existing saves to copy")
    backup.mkdir()
    shutil.copyfile(config["file"], backup / "config.toml")
    copy_tree(saves, backup / "saves")


def check_probe(log):
    require(log.is_file(), "Missing probe log; inspect .last-load")
    lines = log.read_text().splitlines()
    require(not any(line.startswith(("[ERROR]", "[WARN]")) or "script_thread=false" in line
                    for line in lines), "Probe warning, error or wrong thread")
    starts = [i for i, line in enumerate(lines) if line.startswith("[INFO] initialized: observation only;")]
    stops = [i for i, line in enumerate(lines) if line == "[INFO] shutdown"]
    ready = [i for i, line in enumerate(lines) if line.startswith("[INFO] tick frame=")
             and line.endswith(" player_ready=true script_thread=true")]
    require(len(starts) == len(stops) == 1 and ready and starts[0] < ready[0] <= ready[-1] < stops[0],
            "Expected one initialization, ready script-thread tick and shutdown in order")
    return [line for line in lines if line.startswith("[INFO] survey ")]


def check_run(logs, mods, saves, enabled):
    record = json.loads((logs / "last.json").read_text())
    settings = record["settings"]
    require(record["commit"] == HOST[:8], "Different runtime in the run record")
    require(record["exit_code"] == 0 and record["outcome"] == "exited" and not record["bench"]
            and not record["scene"], "Abnormal exit or not a normal title run")
    require(settings["title"]["mods"] == str(mods) and settings["paths"]["saves"] == str(saves)
            and settings["paths"]["logs"] == str(logs), "Run record does not match sandbox")
    loads = logs / ".last-load"
    if enabled:
        require(loads.is_file(), "No host load record")
        entries = loads.read_text().splitlines()
        fields = entries[0].split("\t") if len(entries) == 1 else []
        require(len(fields) == 3 and fields[0] == "loaded" and fields[1].isdigit()
                and fields[2] == f"{MOD}/{LIBRARY}", f"Unexpected load record: {entries}")
    else:
        require(not loads.exists(), "Host attempted to load a disabled mod")
        # With no enabled packages PengVIn doesn't rewrite .last-load. Require
        # positive evidence that the second process actually presented frames.
        reached = False
        with (logs / "last.log").open(errors="replace") as stream:
            for line in stream:
                require("mods: loaded native mod" not in line, "Unexpected native mod on disabled run")
                reached |= "dev.present_limit reached: ending the run" in line
        require(reached, "Disabled run did not reach its frame limit")
    return record["run"]


def phase(runtime, profile, backup, package, session, name, mode, host):
    enabled = name == "enabled"
    logs = session / name
    logs.mkdir()
    # A fresh root per launch prevents yesterday's append-only log or load
    # record from passing today's test. Only these disposable files are removed.
    with tempfile.TemporaryDirectory(dir=session) as directory:
        scratch = Path(directory)
        config, saves, mods = scratch / "config.toml", scratch / "saves", scratch / "mods"
        shutil.copyfile(backup / "config.toml", config)
        copy_tree(backup / "saves", saves)
        copy_tree(package, mods / MOD)
        state = mods / ".pengvin"
        state.mkdir()
        (state / "state.toml").write_text(f"[enabled]\n{MOD} = {str(enabled).lower()}\n")
        env = dict(os.environ, XDG_STATE_HOME=str(scratch / "state"))
        # XDG_STATE_HOME is also the default parent of the launcher's run logs.
        # Always pin paths.logs separately so evidence survives teardown.
        overrides = {"paths.saves": str(saves), "paths.logs": str(logs), "title.mods": str(mods)}
        if not enabled:
            # Only the disabled control may exit early. The enabled run needs
            # a normal exit to exercise NativeMod::shutdown.
            overrides.update({"dev.present_limit": OFF_FRAMES, "audio.mute": True})
        command = [runtime, "run", "--config", config, "--profile", profile or "default"]
        for key, value in overrides.items():
            literal = str(value).lower() if isinstance(value, bool) else value
            command.extend(["--set", f"{key}={literal}"])
        resolved, settings = resolve(command, env)
        require(resolved["file"] == str(config) and resolved["profile"] == profile
                and all(settings[key] == value for key, value in overrides.items()),
                f"PengVIn did not honor the isolated {name} settings")
        require(not enabled or settings.get("dev.present_limit") is None,
                "Remove the frame limit from the play profile before testing shutdown")
        print(f"{name}: isolated launch plan checked", flush=True)
        if mode == "prepare":
            return {"plan": "checked"}
        if mode == "host":
            command = [host, mods, name]
        elif enabled:
            print("Enter free roam, pause/resume, optionally survey on foot with Shift+F8, then exit normally.", flush=True)
        else:
            print("Disabled control: wait for the muted game to close automatically.", flush=True)
        try:
            subprocess.run(command, env=env, check=True)
        finally:
            for path in (mods / ".last-load", state / "logs" / f"{MOD}.log"):
                if path.is_file():
                    shutil.copyfile(path, logs / path.name)
        info = {}
        if mode == "run":
            info["run"] = check_run(logs, mods, saves, enabled)
        log = logs / f"{MOD}.log"
        if enabled:
            info["surveys"] = check_probe(log)
            info["lifecycle"] = "passed"
        else:
            require(not log.exists(), "Probe wrote a log while disabled")
            info["inactive"] = True
        return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    choice = parser.add_mutually_exclusive_group()
    choice.add_argument("--host", dest="mode", action="store_const", const="host",
                        help="exercise the compiled .so with PengVIn's offline loader and a synthetic tick")
    choice.add_argument("--run", dest="mode", action="store_const", const="run",
                        help="launch an interactive playtest, then an automatic disabled control")
    parser.set_defaults(mode="prepare")
    mode = parser.parse_args().mode
    data = xdg("XDG_DATA_HOME", ".local/share") / "PengVIn"
    state = xdg("XDG_STATE_HOME", ".local/state")
    install = (data / "current").resolve(strict=True)
    runtime = install / "pengvin"
    version = output(runtime, "--version")
    require(version == "pengvin 0.3.3" and (install / "channel").read_text().split()[-1:] == [HOST],
            f"Unverified PengVIn build ({version}); review docs/capabilities.md before running")
    package = build()
    host = build_host(install / "source") if mode == "host" else None
    # PengVIn takes this lock exclusively for gameplay. Keep the regular
    # profile idle while copying it and while the private state root is in use.
    lock = state / "PengVIn/run.lock"
    lock.parent.mkdir(parents=True, exist_ok=True)
    with lock.open("ab") as guard:
        try:
            fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError("Close the running title before starting a playtest") from None
        config, settings = resolve([runtime, "run"])
        root = state / MOD / "playtests"
        root.mkdir(parents=True, exist_ok=True)
        session = Path(tempfile.mkdtemp(prefix=f"{mode}-", dir=root))
        print(f"Local backup and evidence: {session}", flush=True)
        backup = session / "backup"
        snapshot(config, settings, backup)
        report = {"mode": mode, "runtime": version, "commit": HOST}
        for name in ("enabled", "disabled"):
            report[name] = phase(runtime, config["profile"], backup, package, session, name, mode, host)
            print(f"{name}: {report[name]}")
        (session / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        print(f"PASS ({mode}). " + ("No game launched." if mode != "run" else "Both launches verified."))
        print(f"Results: {session / 'report.json'}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Playtest stopped: {exc}")

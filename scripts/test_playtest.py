"""Offline tests for the interactive path: no game or real user directories."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import playtest as pt


INIT = "[INFO] initialized: observation only; title timestamp=1 image_size=2\n"
READY = "[INFO] tick frame=17 player_ready=true script_thread=true\n"
STOP = "[INFO] shutdown\n"
LOADED = f"loaded\t123\t{pt.MOD}/{pt.LIBRARY}\n"
LIMIT = "dev.present_limit reached: ending the run\n"


class Playtest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.session = Path(temp.name)
        self.backup = self.session / "backup"
        (self.backup / "saves").mkdir(parents=True)
        (self.backup / "saves/slot").write_text("original")
        (self.backup / "config.toml").write_text("original")
        self.package = self.session / "package"
        self.package.mkdir()
        (self.package / pt.LIBRARY).touch()

    def test_lifecycle_requires_one_ordered_clean_session(self):
        log = self.session / "probe.log"
        survey = "[INFO] survey skipped frame=100: ground unavailable"
        log.write_text(INIT + READY + survey + "\n" + STOP)
        self.assertEqual(pt.check_probe(log), [survey])
        for bad in ["", INIT + READY, INIT + STOP, STOP + INIT + READY, (INIT + READY + STOP) * 2,
                    INIT + READY.replace("true", "false") + STOP, INIT + READY + "[ERROR] panic\n" + STOP]:
            with self.subTest(log=bad), self.assertRaises(RuntimeError):
                log.write_text(bad)
                pt.check_probe(log)

    def test_no_links_into_real_saves(self):
        (self.backup / "saves/link").symlink_to(self.backup / "config.toml")
        with self.assertRaisesRegex(RuntimeError, "link"):
            pt.copy_tree(self.backup / "saves", self.session / "copy")

    def test_no_launch_if_an_override_is_ignored(self):
        def wrong_path(command, env):
            config, settings = self.resolve(command, env)
            settings["paths.saves"] = str(self.backup / "saves")
            return config, settings

        with patch.object(pt, "resolve", wrong_path), patch.object(pt.subprocess, "run") as launch:
            with self.assertRaisesRegex(RuntimeError, "isolated"):
                self.phase("enabled")
            launch.assert_not_called()

    def phase(self, name):
        return pt.phase("pengvin", "spare", self.backup, self.package, self.session, name, "run", None)

    def resolve(self, command, env):
        entries = dict(command[i + 1].split("=", 1) for i, arg in enumerate(command) if arg == "--set")
        if "dev.present_limit" in entries:
            entries["dev.present_limit"] = int(entries["dev.present_limit"])
            entries["audio.mute"] = entries["audio.mute"] == "true"
        return {"file": str(command[command.index("--config") + 1]), "profile": "spare"}, entries

    def fake_game(self, command, env, check):
        config, settings = self.resolve(command, env)
        saves, mods, logs = (Path(settings[key]) for key in ("paths.saves", "title.mods", "paths.logs"))
        enabled = logs.name == "enabled"
        self.assertEqual([p.name for p in mods.iterdir() if not p.name.startswith(".")], [pt.MOD])
        state = pt.tomllib.loads((mods / ".pengvin/state.toml").read_text())
        self.assertEqual(state["enabled"], {pt.MOD: enabled})
        self.assertEqual((saves / "slot").read_text(), "original")
        (saves / "slot").write_text("test progress")
        Path(config["file"]).write_text("test changes")
        if enabled:
            self.assertNotIn("dev.present_limit", settings)
            (mods / ".last-load").write_text(LOADED)
            folder = mods / ".pengvin/logs"
            folder.mkdir()
            (folder / f"{pt.MOD}.log").write_text(INIT + READY + STOP)
        else:
            self.assertEqual(settings["dev.present_limit"], pt.OFF_FRAMES)
            self.assertTrue(settings["audio.mute"])
            (logs / "last.log").write_text(LIMIT)
        (logs / "last.json").write_text(json.dumps({
            "run": logs.name, "exit_code": 0, "outcome": "exited", "bench": None, "scene": None,
            "commit": pt.HOST[:8], "settings": {"title": {"mods": str(mods)},
                "paths": {"saves": str(saves), "logs": str(logs)}}}))

    def test_both_launches_have_independent_copies_and_remove_only_scratch(self):
        with patch.object(pt, "resolve", self.resolve), patch.object(pt.subprocess, "run", self.fake_game):
            self.assertEqual(self.phase("enabled")["lifecycle"], "passed")
            self.assertTrue(self.phase("disabled")["inactive"])
        self.assertEqual((self.backup / "config.toml").read_text(), "original")
        self.assertEqual((self.backup / "saves/slot").read_text(), "original")
        self.assertEqual({p.name for p in self.session.iterdir()}, {"backup", "package", "enabled", "disabled"})
        self.assertEqual((self.session / "enabled/.last-load").read_text(), LOADED)

    def test_disabled_launch_needs_evidence_and_must_not_load_mods(self):
        logs = self.session / "disabled"
        logs.mkdir()
        (logs / "last.json").write_text(json.dumps({
            "run": "off", "exit_code": 0, "outcome": "exited", "bench": None, "scene": None,
            "commit": pt.HOST[:8], "settings": {"title": {"mods": "mods"},
                "paths": {"saves": "saves", "logs": str(logs)}}}))
        for bad in ["", "mods: loaded native mod\n" + LIMIT]:
            (logs / "last.log").write_text(bad)
            with self.assertRaises(RuntimeError):
                pt.check_run(logs, "mods", "saves", False)
        (logs / "last.log").write_text(LIMIT)
        (logs / ".last-load").write_text(LOADED)
        with self.assertRaises(RuntimeError):
            pt.check_run(logs, "mods", "saves", False)

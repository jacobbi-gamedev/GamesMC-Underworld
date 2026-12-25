"""Tests of scripts/game_test.py with a stand-in for the game (fake_game.py). They need no game files."""
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest

HERE = Path(__file__).resolve().parent
SCENARIOS = HERE / "scenarios"
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
sys.path.insert(0, str(HERE))
import fake_game  # noqa: E402
import game_test  # noqa: E402


class RunnerCase(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.base = Path(temporary.name).resolve()
        self.work = self.base / "work"
        self.run_folder = self.base / "run"
        for folder in (self.work, self.run_folder, self.base / "resources"):
            folder.mkdir()
        (self.run_folder / "native-mods.json").write_text("{}")
        self.leash = socket.create_server(("127.0.0.1", 0), backlog=50)
        self.addCleanup(self.leash.close)
        self.held = []

    def arguments(self, *scenarios, consent=("--accept-eula",), where=None):
        files = []
        for number, scenario in enumerate(scenarios):
            if isinstance(scenario, list):
                path = self.base / f"scenario-{number}.json"
                path.write_text(json.dumps({"name": f"scenario {number}", "steps": scenario}))
                scenario = path
            files.append(str(scenario))
        return [sys.executable, str(HERE / "fake_game.py"), "run", *consent, "--work-dir", str(self.work),
                "--resources", str(self.base / "resources"), "--ctl", sys.executable,
                *(where or ("--run", str(self.run_folder))), *files]

    def environment(self, mode):
        env = {k: v for k, v in os.environ.items() if not k.startswith("UNDERFORGE_")}
        return {**env, "UNDERFORGE_FAKE": mode, "UNDERFORGE_FAKE_LEASH": str(self.leash.getsockname()[1])}

    def play(self, *scenarios, mode="", **options):
        """Run the tool and return its exit code and output, after checking that nothing it started is left."""
        done = subprocess.run(self.arguments(*scenarios, **options), env=self.environment(mode), text=True,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
        self.started = self.assert_nothing_left(done.stdout)
        return done.returncode, done.stdout

    def hold(self, timeout):
        self.leash.settimeout(timeout)
        try:
            self.held.append(self.leash.accept()[0])
            return True
        except (TimeoutError, BlockingIOError):
            return False

    def assert_nothing_left(self, output=""):
        while self.hold(0):
            pass
        for connection in self.held:
            connection.settimeout(3)
            try:
                while connection.recv(10):
                    pass
            except ConnectionError:
                pass
            except TimeoutError:
                self.fail(f"a process outlived the run\n{output}")
            finally:
                connection.close()
        count, self.held = len(self.held), []
        return count

    def assert_failed(self, result, step, *texts):
        code, output = result
        self.assertEqual(code, 1, output)
        self.assertIn(f"  FAIL  {step}  (", output)
        self.assertRegex(output, f"(?m)^FAILED: .*: {step}$")
        for text in texts:
            self.assertIn(text, output)


class Results(RunnerCase):
    def test_committed_scenario_passes(self):
        code, output = self.play(SCENARIOS / "underforge-starts.json")
        self.assertEqual(code, 0, output)
        self.assertIn("1 of 1 scenario(s) passed", output)
        self.assertEqual(self.started, 2)
        self.assertEqual(list(self.work.iterdir()), [])

    def test_committed_scenario_fails_without_the_mod(self):
        # Only the runner's own limit is shortened; the expectations are the committed ones.
        scenario = json.loads((SCENARIOS / "underforge-starts.json").read_text())
        scenario["steps"][0]["timeout"] = 0.5
        path = self.base / "short.json"
        path.write_text(json.dumps(scenario))
        self.assert_failed(self.play(path, mode="no-mod"), "Underforge registers")

    def test_deliberate_failure_is_reported(self):
        result = self.play(SCENARIOS / "deliberate-failure.json")
        self.assert_failed(result, "a line that never comes", "within 3 s", "skip  a step after the failure",
                           "| Underforge: server started", "0 of 1 scenario(s) passed")
        kept = list(self.work.iterdir())
        self.assertEqual(len(kept), 1)
        self.assertIn(str(kept[0]), result[1])
        self.assertIn("Underforge: server started", (kept[0] / "server.log").read_text())

    def test_one_failure_fails_the_run_and_the_rest_still_runs(self):
        result = self.play([{"name": "bad", "expect": "never", "timeout": 0.2}], [{"send": "list"}])
        self.assert_failed(result, "bad", "passed: scenario 1", "1 of 2 scenario(s) passed")

    def test_expect_after_send_ignores_older_output(self):
        self.assert_failed(self.play([{"send": "say hello", "expect": "hello"},
                                      {"name": "again", "send": "list", "expect": "hello", "timeout": 0.5}]), "again")

    def test_slow_output_is_waited_for_and_slow_multiplies(self):
        steps = [{"send": "later finally", "expect": "finally", "timeout": 0.2}]
        code, output = self.play(steps, consent=("--accept-eula", "--slow", "20"))
        self.assertEqual(code, 0, output)
        self.assertEqual(self.play(steps)[0], 1)

    def test_absent(self):
        code, output = self.play([{"absent": "trouble", "timeout": 0.2}])
        self.assertEqual(code, 0, output)
        self.assert_failed(self.play([{"send": "later trouble"}, {"name": "quiet", "absent": "trouble", "timeout": 9}]),
                           "quiet", "| [00:00:00] [Server thread/INFO]: trouble")
        self.assert_failed(self.play([{"send": "say trouble", "expect": "trouble"},
                                      {"name": "quiet", "absent": "trouble", "timeout": 0.1}]), "quiet")

    def test_properties_reach_the_server(self):
        path = self.base / "p.json"
        path.write_text(json.dumps({"name": "p", "properties": {"level-type": "a:b"},
                                    "steps": [{"expect": r"level-type is a\\:b$", "timeout": 1}]}))
        code, output = self.play(path)
        self.assertEqual(code, 0, output)

    def test_data_pack_is_in_the_world_before_the_server_starts(self):
        (self.base / "pack").mkdir()
        (self.base / "pack/pack.mcmeta").write_text("{}")
        path = self.base / "p.json"
        path.write_text(json.dumps({"name": "p", "properties": {"level-name": "w"}, "data_pack": "pack",
                                    "steps": [{"expect": r"data packs: w.datapacks.test$", "timeout": 1}]}))
        code, output = self.play(path)
        self.assertEqual(code, 0, output)


class Failures(RunnerCase):
    def test_server_that_never_gets_ready(self):
        self.assert_failed(self.play([{"send": "list"}], mode="never-ready",
                                     consent=("--accept-eula", "--slow", "0.01")),
                           "start the server", "within 1.8 s", "skip  send list", "skip  stop the server")

    def test_crash_at_start(self):
        self.assert_failed(self.play([{"send": "list"}], mode="crash-at-start"), "start the server",
                           "the server crashed: thread 'Server thread' panicked at")

    def test_crash_during_a_step(self):
        for command in ("panic", "panic-and-go-on"):
            with self.subTest(command):
                self.assert_failed(self.play([{"name": "x", "send": command, "expect": "never", "timeout": 20}]),
                                   "x", "the server crashed", "| boom")

    def test_crash_after_the_last_step(self):
        self.assert_failed(self.play([{"send": "panic"}]), "stop the server", "the server crashed")

    def test_server_that_ends_by_itself(self):
        self.assert_failed(self.play([{"name": "x", "send": "vanish", "expect": "never", "timeout": 20}]),
                           "x", "the server ended early with exit code 0")

    def test_quiet_crash_report(self):
        self.assert_failed(self.play([{"send": "report"}]), "stop the server", "quiet trouble")

    def test_bad_exit_code(self):
        self.assert_failed(self.play([{"send": "list"}], mode="bad-exit"), "stop the server", "exit code 7")

    def test_server_that_ignores_stop(self):
        self.assert_failed(self.play([{"send": "deaf"}], consent=("--accept-eula", "--slow", "0.05")),
                           "stop the server", "still running after 3 s")


class Players(RunnerCase):
    def test_two_players_and_a_return(self):
        # Coming back finds the control file of the first visit, which the runner must remove.
        code, output = self.play([{"join": "First"}, {"join": "Second", "draw": True},
                                  {"send": "list", "expect": "There are 2 of"}, {"leave": "First"},
                                  {"send": "list", "expect": "There are 1 of .*: Second$"}, {"join": "First"}])
        self.assertEqual(code, 0, output)
        self.assertEqual(self.started, 4)

    def test_restart(self):
        code, output = self.play([{"join": "Tester"}, {"send": "say before", "expect": "before"}, {"restart": True},
                                  {"absent": "before", "timeout": 0.2}, {"expect": "Underforge: server started"},
                                  {"send": "list", "expect": "There are 0 of"}, {"join": "Tester"}])
        self.assertEqual(code, 0, output)
        self.assertEqual(self.started, 4)
        self.assert_failed(self.play([{"name": "x", "restart": True}], mode="bad-exit"), "x", "exit code 7")

    def test_player_that_cannot_join(self):
        self.assert_failed(self.play([{"name": "x", "join": "Loner", "timeout": 4}]), "x",
                           "the player's last output", "cannot find the server")

    def test_player_that_crashes(self):
        self.assert_failed(self.play([{"join": "Crasher"}, {"name": "x", "expect": "never", "timeout": 20}]), "x",
                           "Crasher crashed: thread")

    def test_control(self):
        code, output = self.play([{"join": "Tester"}, {"control": ["Tester", "status"]},
                                  {"control": ["Tester", "status"], "expect": '"calls": 3', "timeout": 20}])
        self.assertEqual(code, 0, output)

    def test_click_on_an_item(self):
        """The slot of a window that shows the item, not the player's own slot with the same item."""
        def click(what):
            return {"name": "x", "control": ["Tester", "click-slot", what], "expect": "^clicked 301$", "timeout": 2}
        code, output = self.play([{"join": "Tester"}, click("underforge:light"), click("301")])
        self.assertEqual(code, 0, output)
        self.assert_failed(self.play([{"join": "Tester"}, click("underforge:ligh")]), "x", "horizon-ctl menu", "wedge")

    def test_same(self):
        def slots(find):
            return {"control": ["Tester", "menu"], "find": find}
        joined = [{"join": "Tester"}]
        mine = slots(r'"slot":30(?P<slot>\d).*?underforge:(?P<item>\w+)')
        code, output = self.play([*joined, {"same": [mine, {
            "send": "say 0b wedge, 1b light", "find": r"(?P<slot>\d)b (?P<item>\w+)"}]}])
        self.assertEqual(code, 0, output)
        self.assertIn("item=wedge slot=0; item=light slot=1", output)
        self.assert_failed(self.play([*joined, {"name": "x", "same": [mine, {
            "send": "say 0b wedge", "find": r"(?P<slot>\d)b (?P<item>\w+)"}], "timeout": 0.5}]), "x",
            "the views still differ", "item=light slot=1", "  | item=wedge slot=0\n")

    def test_same_picture(self):
        def pictures(*names, box):
            return [{"join": name} for name in names] + [
                {"name": "x", "same": [{"picture": name, "box": box} for name in names], "timeout": 0.5}]
        for box in ([0, 0, 4, 5], [1, 0, 3, 5]):
            with self.subTest(box):
                code, output = self.play(pictures("Tester", "Second", box=box))
                self.assertEqual(code, 0, output)
        code, output = self.play(pictures("Tester", "Another", box=[0, 1, 4, 4]))
        self.assertEqual(code, 0, output)
        self.assert_failed(self.play(pictures("Tester", "Another", box=[0, 0, 4, 5])), "x", "still differ")
        self.assert_failed(self.play(pictures("Tester", "Another", box=[1, 1, 4, 4])), "x", "not inside")

    def test_cut_reads_every_filter(self):
        picture = game_test.cut(fake_game.picture("a"), [1, 1, 2, 4])
        self.assertEqual(list(picture), [x * 70 + y * 9 + c * 5 for y in range(1, 5) for x in (1, 2) for c in range(3)])
        with self.assertRaises(game_test.StepFailed):
            game_test.cut(b"no picture", [0, 0, 1, 1])

    def test_control_that_hangs_or_refuses(self):
        self.assert_failed(self.play([{"join": "Tester"}, {"name": "x", "control": ["Tester", "hang"],
                                                           "timeout": 0.5}]), "x", "no answer within")
        self.assert_failed(self.play([{"join": "Tester"}, {"name": "x", "control": ["Tester", "hang"], "expect": "a",
                                                           "timeout": 1.5}]), "x", "no reply matched /a/")
        self.assert_failed(self.play([{"join": "Tester"}, {"name": "x", "control": ["Tester", "refuse"]}]), "x",
                           "exit code 1", '{"error":"no"}')


class Cleanup(RunnerCase):
    def test_children_of_the_server_are_stopped(self):
        code, output = self.play([{"send": "spawn"}, {"absent": "never", "timeout": 1}])
        self.assertEqual(code, 0, output)
        self.assertEqual(self.started, 2)

    def test_kill_reaches_children_at_once(self):
        # Without this the run above could pass only because the runner itself ends.
        process = game_test.Process([sys.executable, str(HERE / "fake_game.py"), "parent"], self.base,
                                    self.environment(""), self.base / "log")
        self.addCleanup(process.kill)
        self.assertTrue(self.hold(20) and self.hold(20), "the process and its child did not start")
        process.kill()
        self.assertEqual(self.assert_nothing_left(), 2)

    def test_error_in_the_runner(self):
        code, output = self.play([{"join": "Tester"}, {"control": ["Tester", "status"]}], mode="broken-runner")
        self.assertEqual(code, 1, output)
        self.assertIn("a bug in the runner", output)
        self.assertEqual(self.started, 2)

    def start_and_wait_for_a_player(self):
        group = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {}
        runner = subprocess.Popen(self.arguments([{"join": "Tester"}, {"expect": "never", "timeout": 40}]),
                                  env=self.environment(""), stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  text=True, **group)
        self.addCleanup(runner.stdout.close)
        self.addCleanup(runner.wait)
        self.addCleanup(runner.kill)
        self.assertTrue(self.hold(20) and self.hold(20), "the server and the player did not start")
        return runner

    def test_interrupt(self):
        # Windows can send Ctrl+Break to one process group, but not Ctrl+C. Both raise KeyboardInterrupt in the runner.
        for name in ["SIGBREAK"] if os.name == "nt" else ["SIGINT", "SIGTERM"]:
            with self.subTest(name):
                runner = self.start_and_wait_for_a_player()
                runner.send_signal(signal.CTRL_BREAK_EVENT if os.name == "nt" else getattr(signal, name))
                output = runner.communicate(timeout=20)[0]
                self.assertEqual(runner.returncode, 130, output)
                self.assertEqual(self.assert_nothing_left(output), 2)
                self.assertEqual(list(self.work.iterdir()), [])

    @unittest.skipUnless(os.name == "nt", "only Windows job objects cover a killed runner")
    def test_killed_runner(self):
        runner = self.start_and_wait_for_a_player()
        runner.kill()
        runner.wait(10)
        self.assertEqual(self.assert_nothing_left(), 2)


class Setup(RunnerCase):
    def refused(self, *scenarios, text, **options):
        code, output = self.play(*scenarios, **options)
        self.assertEqual(code, 2, output)
        self.assertIn(text, output)
        self.assertEqual(self.started, 0, output)
        self.assertEqual(list(self.work.iterdir()), [])

    def test_eula_needs_consent(self):
        steps = [{"send": "list"}]
        self.refused(steps, consent=(), text="https://www.minecraft.net/eula")
        eula = self.base / "eula.txt"
        for text in ("eula=false\n", "#eula=true\n", "eula=true\neula=false\n", ""):
            eula.write_text(text)
            self.refused(steps, consent=("--eula-file", str(eula)), text="does not say eula=true")
        eula.write_text("# mine\neula=true\n")
        code, output = self.play(steps, consent=("--eula-file", str(eula), "--keep"))
        self.assertEqual(code, 0, output)
        self.assertEqual(next(self.work.glob("*/server/eula.txt")).read_text(), "# mine\neula=true\n")

    def test_missing_pieces(self):
        steps = [{"send": "list"}]
        self.refused(steps, where=("--run", str(self.base)), text="native-mods.json is missing")
        self.refused(steps, where=("--run", str(self.base / "none")), text="is not a folder")
        self.refused(steps, where=("--package", str(self.base)), text="needs --horizon-mod")
        self.refused(steps, [{"sned": "list"}], text="step 1: allowed keys")

    def test_package_is_built(self):
        package = self.base / "package"
        package.mkdir()
        where = ("--package", str(package), "--horizon-mod", sys.executable)
        code, output = self.play([{"send": "list"}], where=where, mode="bad-build")
        self.assertEqual(code, 2, output)
        self.assertIn("could not compile", output)
        code, output = self.play([{"send": "list"}], where=where)
        self.assertEqual(code, 0, output)

    def test_scenario_mistakes(self):
        good = {"send": "list"}
        look = {**good, "find": "(?P<a>There)"}
        path = self.base / "s.json"
        for steps in ([], ["list"], [{}], [{"name": "x"}], [{"expect": ""}], [{"expect": "("}], [{"expect": ".*"}],
                      [{"expect": "a", "absent": "b"}], [{"send": "a", "join": "Tester"}], [{"send": "a\nb"}],
                      [{"send": 1}], [{**good, "timeout": 0}], [{**good, "timeout": "5"}], [{**good, "timeout": True}],
                      [{**good, "name": 1}], [{**good, "draw": True}], [{"join": "Tester", "draw": 1}], [{"join": "a b"}], [{"join": "Tester"}] * 2, [{"leave": "Tester"}],
                      [{"join": "Tester", "expect": "a"}], [{"control": ["Tester", "status"]}],
                      [{"restart": 1}], [{"same": []}], [{"same": [look]}], [{"same": [look, 1]}],
                      [{"same": [look, {**look, "find": "a"}]}], [{"same": [{**look, "find": "a"}] * 2}],
                      [{"same": [look, {**look, "find": "(?P<b>a)"}]}], [{"same": [look, look], "expect": "a"}],
                      [{"same": [look, {"control": ["Tester", "menu"], "find": "(?P<a>a)"}]}],
                      [{"join": "Tester"}, {"same": [look, {"picture": "Tester", "box": [0, 0, 1, 1]}]}],
                      [{"join": "Tester"}, {"same": [{"picture": "Tester", "box": [0, 0, 1, 0]}] * 2}],
                      [{"join": "Tester"}, {"restart": True}, {"leave": "Tester"}],
                      [{"join": "Tester"}, {"control": "Tester"}], [{"join": "Tester"}, {"control": ["Tester"]}]):
            with self.subTest(steps):
                path.write_text(json.dumps({"name": "s", "steps": steps}))
                with self.assertRaises(game_test.SetupError):
                    game_test.load_scenario(path)
        for extra in ({"properties": {"server-ip": "0.0.0.0"}}, {"properties": {"online-mode": "true"}},
                      {"properties": {"motd": "a\nserver-ip=0.0.0.0"}}, {"properties": {"A b": "c"}},
                      {"properties": []}, {"data_pack": "none"}, {"data_pack": 1}, {"name": ""}, {"other": 1}):
            with self.subTest(extra):
                path.write_text(json.dumps({"name": "s", "steps": [good], **extra}))
                with self.assertRaises(game_test.SetupError):
                    game_test.load_scenario(path)
        path.write_text("{")
        with self.assertRaises(game_test.SetupError):
            game_test.load_scenario(path)


if __name__ == "__main__":
    unittest.main()

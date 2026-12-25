#!/usr/bin/env python3
"""Start a dedicated server with the mods, run scenarios against it and report pass or fail.

Usage and the scenario format: docs/development/game-tests.md. Exit codes: 0 all passed, 1 a scenario failed,
2 the run could not start (bad arguments, no EULA consent, broken scenario), 130 interrupted.
Python 3.10+, standard library only.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import zlib

READY = re.compile(r"\bDone \([\d.]+s\)!")
CRASH = re.compile(r"\bpanicked at |crash report (?:has been )?saved to", re.IGNORECASE)
PLAYER = re.compile(r"[A-Za-z0-9_]{3,16}")
ACTIONS = ("expect", "absent", "send", "join", "leave", "control", "restart", "same")
DEFAULT_TIMEOUT = {"join": 180.0, "restart": 180.0, "absent": 5.0}
CONTROL_CALL_LIMIT = 10.0  # horizon-ctl can hang, so a query that is repeated never waits longer than this
PROPERTIES = {
    "difficulty": "normal", "gamemode": "survival", "level-name": "world", "level-seed": "42", "level-type":
    "minecraft:normal", "pause-when-empty-seconds": "-1", "simulation-distance": "6", "spawn-protection": "0",
    "view-distance": "6", "white-list": "false",
}
# These keep the server private to this machine; a scenario cannot change them.
FIXED = {"server-ip": "127.0.0.1", "online-mode": "false", "enable-rcon": "false", "enable-query": "false",
         "management-server-enabled": "false"}


class SetupError(Exception):
    """The run could not start; nothing was tested."""


class StepFailed(Exception):
    """A step did not do what the scenario asked."""


# ---------------------------------------------------------------- processes

if os.name == "nt":
    import ctypes
    from ctypes import wintypes

    class _Limits(ctypes.Structure):  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
        _fields_ = [("times", ctypes.c_int64 * 2), ("flags", wintypes.DWORD), ("working_set", ctypes.c_size_t * 2),
                    ("processes", wintypes.DWORD), ("affinity", ctypes.c_size_t), ("classes", wintypes.DWORD * 2),
                    ("io", ctypes.c_uint64 * 6), ("memory", ctypes.c_size_t * 4)]

    _k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    _k32.CreateJobObjectW.restype = wintypes.HANDLE
    _k32.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
    _k32.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    _k32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    _k32.TerminateJobObject.argtypes = [wintypes.HANDLE, wintypes.UINT]
    _k32.CloseHandle.argtypes = [wintypes.HANDLE]

    def _new_job():
        """A job whose processes Windows ends when its handle closes, even if this script is killed."""
        job = _k32.CreateJobObjectW(None, None)
        limits = _Limits(flags=0x2000)  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if not job or not _k32.SetInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits)):
            raise ctypes.WinError(ctypes.get_last_error())
        return job


class Process:
    """A child process, its output, and everything it starts. Only these processes are ever stopped."""

    def __init__(self, command: list, cwd: Path, env: dict, log: Path):
        self.lines: list[str] = []
        self.crash: str | None = None
        self._input: queue.Queue = queue.Queue()
        self._job = _new_job() if os.name == "nt" else None
        # A group of its own keeps Ctrl+C away from the child, so that we decide how it stops.
        group = ({"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt"
                 else {"start_new_session": True})
        try:
            self.popen = subprocess.Popen([str(c) for c in command], cwd=cwd, env=env, stdin=subprocess.PIPE,
                                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8",
                                          errors="replace", **group)
        except BaseException:
            if self._job:
                _k32.CloseHandle(self._job)
            raise
        try:
            if self._job and not _k32.AssignProcessToJobObject(self._job, int(self.popen._handle)):
                if self.popen.poll() is None:  # one that has already ended cannot be assigned
                    raise ctypes.WinError(ctypes.get_last_error())
            # Two pipes: in one, a line from the game's log could land in the middle of a mod's line.
            self._log = log.open("a", encoding="utf-8")
            self._lock = threading.Lock()
            self._readers = [threading.Thread(target=self._read, args=(stream,), daemon=True)
                             for stream in (self.popen.stdout, self.popen.stderr)]
            for reader in self._readers:
                reader.start()
            threading.Thread(target=self._write, daemon=True).start()
        except BaseException:
            self.kill()
            raise

    def _read(self, stream) -> None:
        for line in stream:
            line = line.rstrip("\r\n")
            with self._lock:
                if not self._log.closed:
                    self._log.write(line + "\n")
                    self._log.flush()
                if self.crash is None and CRASH.search(line):
                    self.crash = line.strip()
                self.lines.append(line)
        stream.close()

    def _write(self) -> None:
        # In a thread, because a write to a program that has stopped reading can block for ever.
        try:
            with self.popen.stdin as console:
                while (text := self._input.get()) is not None:
                    console.write(text + "\n")
                    console.flush()
        except OSError:
            pass  # the process has ended; the waiting step reports that

    def send(self, text: str) -> None:
        self._input.put(text)

    def exit_code(self) -> int | None:
        """The exit code once the process has ended and its last output has been read."""
        code = self.popen.poll()
        if code is not None and self._readers:
            end = time.monotonic() + 2  # a program that it left running can hold the pipes open
            for reader in self._readers:
                reader.join(max(end - time.monotonic(), 0))
            self._readers = []
        return code

    def kill(self) -> None:
        """End the process and everything it started. Safe to call twice."""
        if os.name == "nt":
            if self._job:
                _k32.TerminateJobObject(self._job, 1)
                _k32.CloseHandle(self._job)
                self._job = None
            if self.popen.poll() is None:
                self.popen.kill()
        elif not getattr(self, "_killed", False):
            self._killed = True
            try:
                os.killpg(self.popen.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass  # the whole group has already ended
        self.popen.wait(10)
        self._input.put(None)
        if hasattr(self, "_log"):
            with self._lock:
                self._log.close()


# ---------------------------------------------------------------- scenarios

def load_scenario(path: Path) -> dict:
    """Read and check a scenario, so that a mistake in it is found before a server starts."""
    def bad(why: str):
        raise SetupError(f"{path}: {why}")

    def pattern(value, where: str):
        try:
            if not isinstance(value, str) or not value or re.compile(value).search(""):
                bad(f"{where} must be a regular expression that does not match empty text")
        except re.error as error:
            bad(f"{where}: {error}")

    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        bad(str(error))
    if not isinstance(data, dict) or set(data) - {"name", "description", "properties", "data_pack", "steps"}:
        bad("must be an object with name, steps and optionally description, properties and data_pack")
    if not isinstance(data.get("name"), str) or not data["name"]:
        bad("name is missing")
    if not isinstance(data.get("steps"), list) or not data["steps"]:
        bad("steps must be a list with at least one step")
    properties = data.setdefault("properties", {})
    if not isinstance(properties, dict) or not all(
            isinstance(v, str) and re.fullmatch(r"[a-z0-9.-]+", k) and v.isascii() and v.isprintable() for k, v in properties.items()):
        bad("properties must map server.properties names to one-line ASCII strings")
    if taken := set(properties) & {*FIXED, "server-port"}:
        bad(f"the runner sets {', '.join(sorted(taken))} itself")

    if "data_pack" in data:
        pack = data["data_pack"]
        if not isinstance(pack, str) or not (path.parent / pack / "pack.mcmeta").is_file():
            bad("data_pack must be a folder with a pack.mcmeta, relative to the scenario")
        data["data_pack"] = path.parent / pack

    online: set[str] = set()

    def player_command(value, where: str):
        if not isinstance(value, list) or len(value) < 2 or not all(isinstance(v, str) and v for v in value):
            bad(f"{where} must be a list: the player, then the horizon-ctl command and its arguments")
        if value[0] not in online:
            bad(f"{where}: {value[0]} is not in the game at that point")

    def console_line(value, where: str):
        if not isinstance(value, str) or not value or not value.isprintable():
            bad(f"{where} must be one console line")

    def views(value, where: str):
        """The views that a `same` step compares."""
        if not isinstance(value, list) or len(value) < 2:
            bad(f"{where} must be a list of at least two views")
        kinds = set()
        for view in value:
            keys = frozenset(view) if isinstance(view, dict) else frozenset()
            if keys == {"picture", "box"}:
                player_command([view["picture"], "screenshot"], f"{where}: picture")
                box = view["box"]
                if not isinstance(box, list) or len(box) != 4 or not all(
                        type(n) is int and n >= (i > 1) for i, n in enumerate(box)):
                    bad(f"{where}: box must be x, y, width and height in pixels")
                kinds.add(tuple(box[2:]))
            elif keys in ({"control", "find"}, {"send", "find"}):
                if "control" in view:
                    player_command(view["control"], f"{where}: control")
                else:
                    console_line(view["send"], f"{where}: send")
                pattern(view["find"], f"{where}: find")
                kinds.add(frozenset(re.compile(view["find"]).groupindex))
            else:
                bad(f"{where}: a view has picture and box, or find with control or send")
        if len(kinds) != 1 or not kinds.pop():
            bad(f"{where}: all views must be pictures of one size, or have find with the same named groups")

    for number, step in enumerate(data["steps"], 1):
        where = f"step {number}"
        if not isinstance(step, dict) or set(step) - {"name", "timeout", "draw", *ACTIONS}:
            bad(f"{where}: allowed keys are name, timeout, draw, {', '.join(ACTIONS)}")
        actions = [a for a in ACTIONS if a in step]
        if len(actions) > 1 and "expect" in actions and actions[1] in ("send", "control"):
            actions.remove("expect")
            pattern(step["expect"], f"{where}: expect")
        if len(actions) != 1:
            bad(f"{where}: needs one action; only send and control can be combined, each with expect")
        action = step["action"] = actions[0]
        value = step[action]
        step.setdefault("name", f"{action} {value if isinstance(value, str) else ' '.join(map(str, value))}"
                        if isinstance(value, (str, list)) and action != "same" else action)
        step.setdefault("timeout", DEFAULT_TIMEOUT.get(action, 30.0))
        if not isinstance(step["name"], str) or type(step["timeout"]) not in (int, float) or not (
                0 < step["timeout"] <= 3600):
            bad(f"{where}: name must be text and timeout a number of seconds up to 3600")
        if "draw" in step and (action != "join" or step["draw"] is not True):
            bad(f"{where}: draw is true or left out, and only for join")
        if action in ("expect", "absent"):
            pattern(value, f"{where}: {action}")
        elif action == "send":
            console_line(value, f"{where}: send")
        elif action == "control":
            player_command(value, f"{where}: control")
        elif action == "same":
            views(value, f"{where}: same")
        elif action == "restart":
            if value is not True:
                bad(f"{where}: restart must be true")
            online.clear()
        else:
            if not isinstance(value, str) or not PLAYER.fullmatch(value):
                bad(f"{where}: {action} needs a player name of 3 to 16 letters, digits or underscores")
            if (value in online) == (action == "join"):
                bad(f"{where}: {value} is {'already' if action == 'join' else 'not'} in the game at that point")
            (online.add if action == "join" else online.remove)(value)
    return data


# ---------------------------------------------------------------- one run

def program(folder: Path, name: str) -> Path:
    return folder / (name + (".exe" if os.name == "nt" else ""))


def game_command(run: Path) -> list:
    return [program(run, "horizon-client")]


def control_command(ctl: Path) -> list:
    return [ctl]


def build_command(tool: Path) -> list:
    return [tool]


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def escape(value: str) -> str:
    """A server.properties value, in the Java properties format."""
    return re.sub(r"([\\:=#!])", r"\\\1", value)


def tail(lines: list[str], count: int = 15) -> str:
    return "\n".join(f"  | {line}" for line in lines[-count:]) or "  | (no output)"


def found(find: str, text: str) -> str:
    """What the named groups of a pattern hold in each of its matches. The order of the groups does not count."""
    matches = [dict(sorted(match.groupdict().items())) for match in re.finditer(find, text)]
    return "; ".join(" ".join(f"{name}={value}" for name, value in match.items()) for match in matches)


def cut(png: bytes, box: list[int]) -> bytes:
    """The pixels of a box in a picture, row by row. Only for the kind of PNG that Horizon writes."""
    chunks, at = {}, 8
    while at < len(png):
        size, kind = int.from_bytes(png[at:at + 4], "big"), png[at + 4:at + 8]
        chunks[kind] = chunks.get(kind, b"") + png[at + 8:at + 8 + size]
        at += size + 12
    header = chunks.get(b"IHDR", b"").ljust(13, b"\xff")
    width, height = int.from_bytes(header[:4], "big"), int.from_bytes(header[4:8], "big")
    pixel = {2: 3, 6: 4}.get(header[9])
    if not png.startswith(b"\x89PNG") or header[8] != 8 or not pixel or header[12] != 0:
        raise StepFailed("the picture is not a PNG with 8 bits for each colour and no interlacing")
    x, y, wide, high = box
    if x + wide > width or y + high > height:
        raise StepFailed(f"the box {box} is not inside the picture of {width} x {height}")
    data, stride = zlib.decompress(chunks[b"IDAT"]), width * pixel
    above, rows = bytes(stride), []
    for number in range(y + high):
        start = number * (stride + 1)
        kind, row = data[start], bytearray(data[start + 1:start + 1 + stride])
        for i in range(stride) if kind else ():
            left = row[i - pixel] if i >= pixel else 0
            corner = above[i - pixel] if i >= pixel else 0
            if kind == 4:
                guess = left + above[i] - corner
                near = min((left, above[i], corner), key=lambda value: abs(guess - value))
            else:
                near = {1: left, 2: above[i], 3: (left + above[i]) // 2}[kind]
            row[i] = (row[i] + near) & 255
        above = row
        if number >= y:
            rows.append(bytes(row[x * pixel:(x + wide) * pixel]))
    return b"".join(rows)


class Session:
    """One server in a fresh folder, with the players that join it."""

    def __init__(self, args, scenario: dict, work: Path):
        self.args, self.scenario, self.work = args, scenario, work
        self.port = 0
        self.server: Process | None = None
        self.players: dict[str, Process] = {}
        self.started: list[Process] = []
        # Settings of the caller's own Horizon must not change the test, and the test must not touch its profile.
        self.env = {k: v for k, v in os.environ.items() if not k.upper().startswith("HORIZON_")}
        self.env.update(HORIZON_TELEMETRY_URL="off", HORIZON_NO_AUDIO="1", HORIZON_HOME=str(work / "home"),
                        HORIZON_LAUNCHER_HOME=str(work / "launcher"), XDG_DATA_HOME=str(work / "data"),
                        XDG_CONFIG_HOME=str(work / "config"))

    def start(self, command: list, cwd: Path, log: str) -> Process:
        try:
            process = Process(command, cwd, self.env, self.work / log)
        except OSError as error:
            raise SetupError(f"cannot start {command[0]}: {error}") from error
        self.started.append(process)
        return process

    def check_alive(self) -> None:
        """Fail if the server or a player has crashed or ended."""
        for name, process in [("the server", self.server), *self.players.items()]:
            code = process.exit_code()
            if process.crash:
                raise StepFailed(f"{name} crashed: {process.crash}\n{tail(process.lines, 30)}")
            if code is not None:
                raise StepFailed(f"{name} ended early with exit code {code}\n{tail(process.lines)}")

    def wait_line(self, pattern: re.Pattern | str, timeout: float, start: int = 0,
                  explain: Process | None = None) -> str:
        """Wait for a server output line at index `start` or later, and return it."""
        deadline, at = time.monotonic() + timeout, start
        while True:
            expired = time.monotonic() >= deadline  # taken first, so that the output is always read once more
            self.check_alive()
            while at < len(self.server.lines):
                at += 1
                if re.search(pattern, self.server.lines[at - 1]):
                    return self.server.lines[at - 1]
            if expired:
                text = pattern if isinstance(pattern, str) else pattern.pattern
                extra = f"\n  the player's last output:\n{tail(explain.lines)}" if explain else ""
                raise StepFailed(f"no server output matched /{text}/ within {timeout:g} s\n"
                                 f"  the server's last output:\n{tail(self.server.lines)}{extra}")
            time.sleep(0.05)

    def start_server(self) -> None:
        self.run_server(180 * self.args.slow)

    def run_server(self, timeout: float) -> None:
        """Start the server in its folder. A world that is there already is loaded again."""
        folder = self.work / "server"
        folder.mkdir(exist_ok=True)
        if pack := self.scenario.get("data_pack"):
            world = {**PROPERTIES, **self.scenario["properties"]}["level-name"]
            shutil.copytree(pack, folder / world / "datapacks/test", dirs_exist_ok=True)
        self.port = free_port()  # the last one can stay blocked for a while
        # The text is the caller's own accepted file, or stands for their --accept-eula.
        (folder / "eula.txt").write_text(self.args.eula_text, encoding="latin-1")
        properties = {**PROPERTIES, **self.scenario["properties"], **FIXED, "server-port": str(self.port)}
        (folder / "server.properties").write_text(
            "".join(f"{k}={escape(v)}\n" for k, v in properties.items()), encoding="ascii")
        self.server = self.start([*game_command(self.args.run), "--resources", self.args.resources, "--dedicated",
                                  "--nogui"], folder, "server.log")
        self.wait_line(READY, timeout)

    def step(self, step: dict) -> None:
        action, value, timeout = step["action"], step[step["action"]], step["timeout"]
        if action != "absent":
            timeout *= self.args.slow
        self.check_alive()
        before = len(self.server.lines)
        if action == "expect":
            self.wait_line(value, timeout)
        elif action == "absent":
            deadline, at = time.monotonic() + timeout, 0
            while True:
                expired = time.monotonic() >= deadline
                self.check_alive()
                while at < len(self.server.lines):
                    at += 1
                    if re.search(value, self.server.lines[at - 1]):
                        raise StepFailed(f"the server printed a line that must be absent:\n"
                                         f"{tail([self.server.lines[at - 1]])}")
                if expired:
                    return
                time.sleep(0.05)
        elif action == "send":
            self.server.send(value)
            if "expect" in step:
                self.wait_line(step["expect"], timeout, before)
        elif action == "join":
            self.join(value, timeout, before, step.get("draw", False))
        elif action == "leave":
            self.players.pop(value).kill()
            self.wait_line(rf"\b{value} left the game", timeout, before)
        elif action == "restart":
            self.stop_server()
            self.run_server(timeout)
        elif action == "same":
            self.same(value, timeout)
        else:
            self.control(value, step.get("expect"), timeout)

    def join(self, name: str, timeout: float, before: int, draw: bool) -> None:
        folder = self.work / f"player-{name}"
        folder.mkdir(exist_ok=True)
        control = self.control_file(name)
        control.unlink(missing_ok=True)  # a file left by an earlier client would stop this one from listening
        self.players[name] = client = self.start(
            [*game_command(self.args.run), "--offscreen" if draw else "--headless", "--control-socket", control, "--resources",
             self.args.resources, "--game-dir", folder, "--player-dir", folder, "--server",
             f"127.0.0.1:{self.port}", "--name", name], folder, f"player-{name}.log")
        self.wait_line(rf"\b{name} joined the game", timeout, before, client)

    def view(self, view: dict, timeout: float) -> str:
        if "picture" in view:
            path = self.work / f"{view['picture']}.png"
            self.control([view["picture"], "screenshot", str(path)], None, timeout)
            return "picture " + hashlib.sha256(cut(path.read_bytes(), view["box"])).hexdigest()[:16]
        if "control" in view:
            return found(view["find"], self.control(view["control"], view["find"], timeout))
        before = len(self.server.lines)
        self.server.send(view["send"])
        return found(view["find"], self.wait_line(view["find"], timeout, before))

    def same(self, views: list[dict], timeout: float) -> None:
        """Ask all views again and again, because the game goes on between two questions, until they agree."""
        deadline = time.monotonic() + timeout
        while True:
            seen = [self.view(view, max(deadline - time.monotonic(), 1)) for view in views]
            if len(set(seen)) == 1:
                say(f"        {seen[0]}")
                return
            if time.monotonic() >= deadline:
                raise StepFailed(f"the views still differ after {timeout:g} s:\n{tail(seen)}")
            time.sleep(0.2)

    def control_file(self, name: str) -> Path:
        return self.work / f"{name}.json"  # with .json, Horizon uses the same transport on every system

    def control(self, words: list[str], expect: str | None, timeout: float) -> str:
        """Run horizon-ctl once, or with `expect` again and again until its reply matches. Return the reply."""
        player, *command = words
        if command[0] == "click-slot" and ":" in command[-1]:
            # The slots of an open window start at 300, those below are the player's own.
            shows = rf'"slot":(3\d\d),"stack":\{{[^}}]*"item":"{re.escape(command[-1])}"'
            command[-1] = re.search(shows, self.control([player, "menu"], shows, timeout))[1]
        deadline = time.monotonic() + timeout
        last = []
        while True:
            left = max(deadline - time.monotonic(), 0.1)
            limit = left if expect is None else min(left, CONTROL_CALL_LIMIT)
            call = self.start([*control_command(self.args.ctl), "--socket", self.control_file(player), *command],
                              self.work, "control.log")
            try:
                end = time.monotonic() + limit
                while (code := call.exit_code()) is None and time.monotonic() < end:
                    self.check_alive()
                    time.sleep(0.05)
            finally:
                call.kill()
                self.started.remove(call)
            reply = "\n".join(call.lines)
            last = call.lines or last  # the call that the deadline cuts off says nothing
            result = f"exit code {code}" if code is not None else f"no answer within {limit:.0f} s"
            if code == 0 and (expect is None or re.search(expect, reply)):
                return reply
            self.check_alive()
            if expect is None or time.monotonic() >= deadline:
                wanted = f" and no reply matched /{expect}/ within {timeout:g} s" if expect else ""
                raise StepFailed(f"horizon-ctl {' '.join(command)}: {result}{wanted}\n"
                                 f"  its last reply:\n{tail(last)}")
            time.sleep(0.5)

    def stop_server(self) -> None:
        self.check_alive()
        while self.players:
            self.players.popitem()[1].kill()
        self.server.send("stop")
        timeout = 60 * self.args.slow
        deadline = time.monotonic() + timeout
        while (code := self.server.exit_code()) is None and time.monotonic() < deadline:
            time.sleep(0.05)
        if self.server.crash:
            raise StepFailed(f"the server crashed: {self.server.crash}\n{tail(self.server.lines, 30)}")
        if code != 0:
            what = f"ended with exit code {code}" if code is not None else f"was still running after {timeout:g} s"
            raise StepFailed(f"the server {what}\n{tail(self.server.lines)}")
        if reports := sorted(p for p in self.work.rglob("crash-reports/*") if p.is_file()):
            raise StepFailed("crash report found:\n" + tail(
                reports[0].read_text(encoding="utf-8", errors="replace").splitlines()[:15]))

    def close(self) -> None:
        for process in reversed(self.started):
            try:
                process.kill()
            except (OSError, subprocess.TimeoutExpired) as error:
                say(f"  warning: could not stop process {process.popen.pid}: {error}")


def say(text: str) -> None:
    print(text, flush=True)


def remove(folder: Path) -> None:
    for _ in range(20):  # Windows frees the files of an ended process a moment later
        shutil.rmtree(folder, ignore_errors=True)
        if not folder.exists():
            return
        time.sleep(0.25)
    say(f"  warning: could not remove {folder}")


def run_scenario(args, scenario: dict) -> bool:
    """Run one scenario, print a line for each step and return whether all of them passed."""
    say(f"\n{scenario['name']}")
    work = Path(tempfile.mkdtemp(prefix="uf-game-", dir=args.work_dir)).resolve()
    session = Session(args, scenario, work)
    steps = [("start the server", session.start_server),
             *((s["name"], lambda s=s: session.step(s)) for s in scenario["steps"]),
             ("stop the server", session.stop_server)]
    failed = None
    keep = args.keep
    try:
        for number, (name, action) in enumerate(steps):
            begun = time.monotonic()
            try:
                action()
            except StepFailed as error:
                failed = name
                say(f"  FAIL  {name}  ({time.monotonic() - begun:.1f} s)")
                say("        " + str(error).replace("\n", "\n        "))
                for skipped, _ in steps[number + 1:]:
                    say(f"  skip  {skipped}")
                break
            say(f"  ok    {name}  ({time.monotonic() - begun:.1f} s)")
        keep = keep or failed is not None
    finally:
        old = signal.signal(signal.SIGINT, signal.SIG_IGN)  # a second Ctrl+C must not leave a game running
        try:
            session.close()
            if keep:
                say(f"  files kept in {work}")
            else:
                remove(work)
        finally:
            signal.signal(signal.SIGINT, old)
    say(f"FAILED: {scenario['name']}: {failed}" if failed else f"passed: {scenario['name']}")
    return failed is None


# ---------------------------------------------------------------- command line

def eula_text(args) -> str:
    """The contents of eula.txt. Only the person who runs this can accept the EULA, never this script."""
    if args.accept_eula:
        return "# Accepted by the person who ran scripts/game_test.py with --accept-eula\neula=true\n"
    if args.eula_file:
        text = args.eula_file.read_text(encoding="latin-1")
        values = re.findall(r"^[ \t]*eula[ \t]*[=:][ \t]*(\S*)[ \t]*$", text, re.MULTILINE)
        if values and values[-1].lower() == "true":
            return text
        raise SetupError(f"{args.eula_file} does not say eula=true")
    raise SetupError("a server needs your consent to the Minecraft EULA (https://www.minecraft.net/eula). If you have "
                     "accepted it, pass --accept-eula, or --eula-file with your own accepted eula.txt")


def build(tool: Path, package: Path, timeout: float) -> Path:
    """Build a staged package with cargo-horizon-mod and return the run folder it lays out."""
    say(f"building {package}")
    with tempfile.TemporaryDirectory(prefix="uf-build-") as logs:
        # `run` builds first; with --help the game prints its options and exits.
        process = Process([*build_command(tool), "horizon-mod", "run", "--", "--help"], package, dict(os.environ),
                          Path(logs) / "build.log")
        try:
            deadline = time.monotonic() + timeout
            while (code := process.exit_code()) is None and time.monotonic() < deadline:
                time.sleep(0.1)
        finally:
            process.kill()
    if code != 0:
        raise SetupError(f"the build {'took too long' if code is None else f'failed with exit code {code}'}\n"
                         f"{tail(process.lines, 30)}")
    runs = [p.parent for p in package.glob("target/horizon-mod/native/*/run/native-mods.json")]
    if len(runs) != 1:
        raise SetupError(f"expected one run folder under {package}, found {len(runs)}; pass the right one with --run")
    return runs[0]


def parse(argv: list[str] | None) -> argparse.Namespace:
    def folder(text: str) -> Path:
        path = Path(text).resolve()
        if not path.is_dir():
            raise argparse.ArgumentTypeError(f"{text} is not a folder")
        return path

    def file(text: str) -> Path:
        path = Path(text).resolve()
        if not path.is_file():
            raise argparse.ArgumentTypeError(f"{text} is not a file")
        return path

    def positive(text: str) -> float:
        value = float(text)
        if not 0 < value <= 100:
            raise argparse.ArgumentTypeError("must be above 0 and at most 100")
        return value

    env = os.environ.get
    p = argparse.ArgumentParser(description="Run scenarios against a dedicated server with the mods.",
                                epilog="See docs/development/game-tests.md.")
    p.add_argument("scenarios", nargs="+", type=file, metavar="SCENARIO", help="scenario file (JSON)")
    p.add_argument("--resources", type=folder, default=env("UNDERFORGE_RESOURCES"),
                   help="resources made by horizon-prepare (or UNDERFORGE_RESOURCES)")
    p.add_argument("--run", type=folder, default=env("UNDERFORGE_RUN"),
                   help="run folder with the game and its mods (or UNDERFORGE_RUN)")
    p.add_argument("--package", type=folder, help="staged package to build instead of using --run")
    p.add_argument("--horizon-mod", type=file, default=env("UNDERFORGE_HORIZON_MOD"),
                   help="cargo-horizon-mod program, for --package (or UNDERFORGE_HORIZON_MOD)")
    p.add_argument("--ctl", type=file, default=env("UNDERFORGE_HORIZON_CTL"),
                   help="horizon-ctl program, for control steps (or UNDERFORGE_HORIZON_CTL)")
    consent = p.add_mutually_exclusive_group()
    consent.add_argument("--accept-eula", action="store_true",
                         help="state that you have accepted the Minecraft EULA")
    consent.add_argument("--eula-file", type=file, help="your own eula.txt that says eula=true")
    p.add_argument("--slow", type=positive, default=1.0, metavar="N", help="multiply every timeout by N")
    p.add_argument("--work-dir", type=folder, help="where to make the temporary folders (default: the system's)")
    p.add_argument("--keep", action="store_true", help="keep the folders of passed scenarios too")
    return p.parse_args(argv)


def run(args) -> int:
    # Everything that can be wrong is checked before anything starts.
    scenarios = [load_scenario(path) for path in args.scenarios]
    args.eula_text = eula_text(args)
    if not args.resources:
        raise SetupError("--resources is missing")
    if any(s["action"] == "control" for scenario in scenarios for s in scenario["steps"]) and not args.ctl:
        raise SetupError("a scenario has control steps: pass --ctl")
    if args.package:
        if not args.horizon_mod:
            raise SetupError("--package needs --horizon-mod")
        args.run = build(args.horizon_mod, args.package, 900 * args.slow)
    if not args.run:
        raise SetupError("pass --run or --package")
    for name in (game_command(args.run)[0], args.run / "native-mods.json"):
        if not Path(name).is_file():
            raise SetupError(f"{args.run} is not a run folder: {Path(name).name} is missing")
    results = [run_scenario(args, scenario) for scenario in scenarios]
    say(f"\n{sum(results)} of {len(results)} scenario(s) passed")
    return 0 if all(results) else 1


def interrupt(*_) -> None:
    raise KeyboardInterrupt


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(errors="backslashreplace")  # game output can hold any character
    for name in ("SIGTERM", "SIGHUP", "SIGBREAK"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), interrupt)
    try:
        return run(parse(argv))
    except (SetupError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("interrupted; the processes this run started have been stopped", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())

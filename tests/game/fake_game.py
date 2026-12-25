"""A tiny stand-in for Horizon, horizon-ctl and cargo-horizon-mod, so that the runner is tested without the game.

`python fake_game.py run ARGS` runs scripts/game_test.py with these stand-ins in place of the real programs.
Every stand-in connects to the port in UNDERFORGE_FAKE_LEASH and holds the connection until it ends, which lets a
test see whether any of them outlived the run.
"""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import zlib

MODE = os.environ.get("UNDERFORGE_FAKE", "")


def leash():
    s = socket.create_connection(("127.0.0.1", int(os.environ["UNDERFORGE_FAKE_LEASH"])))
    s.sendall(b"x")
    return s


def log(text):
    print(f"[00:00:00] [Server thread/INFO]: {text}", flush=True)


def mod(text):
    print(text, file=sys.stderr, flush=True)


def panic(code=101):
    mod("thread 'Server thread' panicked at src/lib.rs:1:1:\nboom")
    os._exit(code)


def serve():
    if "eula=true" not in Path("eula.txt").read_text():
        log("You need to agree to the EULA in order to run the server.")
        os._exit(0)
    settings = dict(line.split("=", 1) for line in Path("server.properties").read_text().splitlines())
    if MODE == "crash-at-start":
        panic()
    if MODE != "no-mod":
        mod("Underforge: loaded 3 definition(s), content 0123")
    if MODE == "never-ready":
        time.sleep(60)
    log("level-type is " + settings["level-type"])
    log("data packs: " + ", ".join(sorted(str(p.parent) for p in Path(settings["level-name"], "datapacks").glob("*/pack.mcmeta"))))
    listener = socket.create_server((settings["server-ip"], int(settings["server-port"])))
    online = []

    def player(connection):
        name = connection.recv(100).decode()
        online.append(name)
        log(f"System chat: {name} joined the game")
        try:
            while connection.recv(100):
                pass
        except OSError:
            pass
        online.remove(name)
        log(f"System chat: {name} left the game")

    def accept():
        while True:
            threading.Thread(target=player, args=(listener.accept()[0],), daemon=True).start()

    threading.Thread(target=accept, daemon=True).start()
    log('Done (0.001s)! For help, type "help"')
    if MODE != "no-mod":
        mod("Underforge: server started")
    deaf = False
    blocks = {}
    for line in sys.stdin:
        word, _, rest = line.strip().partition(" ")
        if word == "list":
            log(f"System chat: There are {len(online)} of a max of 20 players online: {', '.join(online)}")
        elif word == "setblock":
            *position, block = rest.split()
            blocks[tuple(position)] = block
            log(f"System chat: Changed the block at {', '.join(position)}")
        elif word == "execute":  # only: if block X Y Z BLOCK
            *position, block = rest.split()[2:]
            log("System chat: Test " + ("passed" if blocks.get(tuple(position)) == block else "failed"))
        elif word == "give":
            name, item, count = rest.split()
            log(f"System chat: Gave {count} [{item.split(':')[1].capitalize()}] to {name}")
        elif word == "say":
            log(rest)
        elif word == "later":
            threading.Timer(1.0, log, (rest,)).start()
        elif word == "panic":
            panic()
        elif word == "panic-and-go-on":
            mod("thread 'worker' panicked at src/lib.rs:1:1:\nboom")
        elif word == "vanish":
            os._exit(0)
        elif word == "report":
            folder = Path(os.environ["HORIZON_HOME"], "crash-reports")
            folder.mkdir(parents=True)
            (folder / "crash-1-server.txt").write_text("---- Minecraft Crash Report ----\nquiet trouble")
        elif word == "spawn":
            subprocess.Popen([sys.executable, __file__, "child"])
        elif word == "deaf":
            deaf = True
        elif word == "stop" and not deaf:
            os._exit(7 if MODE == "bad-exit" else 0)


def play(argv):
    name = argv[argv.index("--name") + 1]
    control = Path(argv[argv.index("--control-socket") + 1])
    if control.exists():
        sys.exit("the control socket exists already")
    control.write_text("{}")
    if name == "Loner":
        mod("cannot find the server")
        time.sleep(60)
    host, port = argv[argv.index("--server") + 1].split(":")
    connection = socket.create_connection((host, int(port)))
    connection.sendall(name.encode())
    if name == "Crasher":
        time.sleep(0.3)
        panic()
    time.sleep(60)


def picture(name):
    """A picture of 4 x 5 pixels, each row with another PNG filter. Only the first pixel depends on the player."""
    rows = [[(len(name) if x == y == 0 else x * 70 + y * 9 + c * 5) & 255 for x in range(4) for c in range(3)]
            for y in range(5)]
    data = b""
    for kind, row in enumerate(rows):
        above = rows[kind - 1] if kind else [0] * 12
        data += bytes([kind])
        for i, value in enumerate(row):
            left, corner = (row[i - 3], above[i - 3]) if i >= 3 else (0, 0)
            guess = left + above[i] - corner
            near = min((left, above[i], corner), key=lambda v: abs(guess - v))
            data += bytes([(value - [0, left, above[i], (left + above[i]) // 2, near][kind]) & 255])

    def chunk(kind, body):
        return len(body).to_bytes(4, "big") + kind + body + zlib.crc32(kind + body).to_bytes(4, "big")
    header = (4).to_bytes(4, "big") + (5).to_bytes(4, "big") + bytes([8, 2, 0, 0, 0])
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(data)) + chunk(b"IEND", b"")


def control(argv):
    socket_file, command = Path(argv[1]), argv[2]
    if not socket_file.exists():
        sys.exit(3)
    if command == "hang":
        time.sleep(60)
    if command == "refuse":
        print('{"error":"no"}')
        sys.exit(1)
    if command == "menu":
        slots = [(4, "light"), (300, "wedge"), (301, "light")]
        stacks = [{"slot": n, "stack": {"count": 1, "enchantments": [], "item": f"underforge:{item}"}} for n, item in slots]
        print(json.dumps({"slots": stacks}, separators=(",", ":")))
        return
    if command == "screenshot":
        Path(argv[3]).write_bytes(picture(socket_file.stem))
        return
    if command == "click-slot":
        print("clicked", *argv[3:])
        return
    # The real one also answers with an error until the player's connection is ready.
    calls = socket_file.with_suffix(".calls")
    count = int(calls.read_text()) + 1 if calls.exists() else 1
    calls.write_text(str(count))
    print(json.dumps({"calls": count}))


def build():
    assert sys.argv[2:] == ["horizon-mod", "run", "--", "--help"], sys.argv
    if MODE == "bad-build":
        sys.exit("error: could not compile")
    run = Path("target/horizon-mod/native/abc/run")
    run.mkdir(parents=True)
    (run / "native-mods.json").write_text("{}")


def runner(argv):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
    import game_test
    game_test.game_command = lambda run: [sys.executable, __file__, "game"]
    game_test.control_command = lambda ctl: [sys.executable, __file__, "ctl"]
    game_test.build_command = lambda tool: [sys.executable, __file__, "build"]
    game_test.CONTROL_CALL_LIMIT = 1.0
    if MODE == "broken-runner":
        def broken(*_):
            raise RuntimeError("a bug in the runner")
        game_test.Session.control = broken
    sys.exit(game_test.main(argv))


if __name__ == "__main__":
    role, args = sys.argv[1], sys.argv[2:]
    if role == "run":
        runner(args)
    held = leash()
    if role == "parent":
        subprocess.Popen([sys.executable, __file__, "child"])
    if role in ("parent", "child"):
        time.sleep(60)
    elif role == "ctl":
        control(args)
    elif role == "build":
        build()
    elif "--dedicated" in args:
        serve()
    else:
        play(args)

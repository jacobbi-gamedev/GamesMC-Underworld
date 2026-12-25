# Running a mod in the game

These steps ran on Windows 11 on 2026-12-25 with Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84` and Minecraft
26.4.1, without a game window: in single player, and on a dedicated server with clients on the same machine. A windowed
play session was not tried.

You need your own legal copy of Minecraft: Java Edition. Never commit game files or prepared resources.

## Once: prepare the game files

1. Build `cargo-horizon-mod` and `horizon-prepare` as described in [Horizon toolchain](horizon-toolchain.md).
2. Have a Minecraft folder with version 26.4.1 (`versions`, `libraries`, `assets`), its `server.jar` and Java 25. The
   version's JSON file gives the address and SHA-1 of `server.jar` under `downloads.server`.
3. From the Horizon checkout, in PowerShell:

```powershell
.\target\fast\horizon-prepare.exe --prepare --complete --root . --minecraft-dir MINECRAFT --server-jar MINECRAFT\server.jar --java-home JAVA25 --output RESOURCES
.\target\fast\horizon-prepare.exe --check --root . --output RESOURCES
```

The first command took 51 s. Without `--prepare` a first run fails with `manifest.json is missing`. The second must exit
with code 0.

## Build and stage a mod

For Underforge itself, first [stage the package](native-staging.md) into a new folder and work there.

Work on a copy of the mod outside this repository, because the tool adds an SDK folder of its own. Set
`HORIZON_HOME`, `HORIZON_LAUNCHER_HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` to scratch folders to keep your normal
Horizon profile untouched, and `HORIZON_TELEMETRY_URL=off` to send no telemetry.

The Windows SDK needs Rust 1.99.1 for `x86_64-pc-windows-gnu`: point `HORIZON_RUSTC` and `CARGO` at that toolchain. Linking
also needs `dlltool` **and** `as` on `PATH`, from a MinGW-w64 toolchain. Rust ships `dlltool` alone, and then the build
stops with `dlltool.exe: CreateProcess`.

```powershell
cargo-horizon-mod.exe horizon-mod check
cargo-horizon-mod.exe horizon-mod build
cargo-horizon-mod.exe horizon-mod run -- --help
```

The `run` command copies the game, the mod and `native-mods.json` to
`target\horizon-mod\native\ee172b7b26eb\run`, prints the game's options and exits. Repeat it after each change. `check` also
needs `rustc` on `PATH` and the `wasm32-unknown-unknown` target; it may add that target to the toolchain through `rustup`.

## Run

```powershell
.\horizon-client.exe --headless --developer-single-player --resources RESOURCES --game-dir SCRATCH --world Test --test-terrain --no-pause
```

`--developer-single-player` needs no account and refuses servers. A native mod has no `log` crate in the SDK, so our mods
write to standard error with `eprintln!`. A game without a window does not stop by itself, and `--world-frames` does not
end it either. Stop that process, or drive it with `horizon-ctl`.

### On a dedicated server

To check this automatically, use the [game test runner](game-tests.md). By hand:

The same program is the server. Whoever runs it must accept the [Minecraft EULA](https://www.minecraft.net/eula) and write
`eula=true` in `eula.txt` themselves; an agent does so only after the owner has agreed. In an empty folder with that file
and a `server.properties` that sets `server-ip=127.0.0.1`, `online-mode=false` and a free `server-port`:

```powershell
horizon-client.exe --resources RESOURCES --dedicated --nogui
horizon-client.exe --headless --control-socket SOCKET --resources RESOURCES --game-dir CLIENT --server 127.0.0.1:25599 --name Tester
```

Start the second program in another window. Wait for `Tester joined the game`, which can take a minute on a busy machine.
Type `stop` in the server's window to end it. `horizon-ctl --socket SOCKET state` and its other commands inspect and move
the test player; build it in the Horizon checkout with `cargo build --profile fast -p horizon-ctl`.

## Underforge in the log

The mod prints one line when it registers and one when a server or single-player world has started. On a dedicated server
on 2026-12-25 (times are seconds since the start; other lines left out):

```
   0.1 Underforge: ModCore registered 1 definition(s)
   9.7 [02:55:18] [Server thread/INFO]: Done (9.677s)! For help, type "help"
  10.6 Underforge: server started
  18.1 [02:55:27] [Server thread/INFO]: System chat: Tester joined the game
```

A client prints only the first line, because it runs no server. If neither line appears, check that `native-mods.json`
beside the game names `mod_underforge.dll`.

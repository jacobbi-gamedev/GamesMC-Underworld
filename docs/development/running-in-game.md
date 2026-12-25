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

To host a world, see [Running a server](../dedicated-server.md). To check a mod automatically, use the
[game test runner](game-tests.md). By hand:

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

### Questbook

Press J in the world to open the questbook. The key can be rebound. Use Left and
Right to browse, Tab to select a prerequisite or successor and Space to follow it.
Press Enter to claim, R to refresh and Escape to close. The buttons provide the
same actions with the mouse. Completion unlocks successors before a reward is
claimed. The server owns the credit balance and claim receipts.

To check the first reward, start with an empty hand and stroke the reed until
you have three fibre. Open the book. The reed should show 3/3 and offer one
credit. Click Claim, save, reopen the same world and try again. Refresh and
follow the link to the wedge. Expect one credit and an active wedge quest.

On Windows at the pinned build this passed in an offscreen single-player
test world with a reed placed by command, survival gathering at 960×540
and a reload at 1280×720. The SDK tests also replay requests across two
simulated reconnects and check inventory rollback. On a dedicated server
the book opened, showed 3/3, and three claims in a row paid one credit.
A live reconnect after a claim remains untested.

### Startup messages

The mod prints one line when it registers. When a server or single-player world has started, it prints which of our blocks
and items the game knows. On a dedicated server on 2026-12-25 (times are seconds since the start; other lines left out, the
hash shortened):

```
   0.3 Underforge: loaded 3 definition(s), content df090fc3...
  12.0 Underforge: server started
  12.0 Underforge: minecraft:block has underforge:light
  12.0 Underforge: minecraft:item has underforge:light, underforge:nap
```

A client prints only the first line, because it runs no server. If no line appears, check that `native-mods.json`
beside the game names `mod_underforge.dll`. `lacks` instead of `has` means that the game did not load our block and item
files; its log says why. That case was not provoked.

## The first chain

On a dedicated server on 2026-12-25, in a flat world with `minecraft:stone` as the rock, besides the two [committed scenarios](game-tests.md#committed-scenarios):

| Tried | Result |
| --- | --- |
| Cutting stone with the wedge | 81 ticks; the data says 80 |
| Two players at one heel | Each made their own from their own fibre, one with a shift-click that made two |
| Two players using one screen with 16 grit | One got 16, the other none |
| Restart with 5 grit in a screen that shares its site with two others | The next product came at the right tick, and nothing was lost |
| Removing the wall behind a screen with 16 grit | The screen and 16 grit dropped |

The look of the blocks, the window and the names was checked in pictures from a drawing client. Not tried: single player,
explosions, unloading and reloading only a chunk, and the ingredient lines under a picture in the window.

## Content from data

The block `light` and the item `nap` exist only as files under `mods/underforge/data/` and `assets/`. On that server, with one
client without a window, on 2026-12-25:

| Tried | Result |
| --- | --- |
| `setblock 0 -60 3 underforge:light`, then `execute if block` | It is `underforge:light` and not `minecraft:stone`, its template; the client sees the same |
| Block light on the client | 12 at the block, one less for each block away |
| `give` of both, then the client's inventory | Both arrive. An unknown id is refused as `Unknown item` |
| Names, from translation keys sent to the client | `Light` and `Nap` |
| Breaking and placing the light | It drops itself, can be picked up and placed again, and is still there after a restart |
| Eating a nap at 0 food | Food 4, saturation 2.0, one nap less |

In changed copies of the package, a tool without its item was skipped: `Underforge: content skipped: tool
underforge:wedge from content (definitions/tool/wedge.json) needs item underforge:wedge, which nothing defines`, with the same text in
the server's log as a loading warning. A recipe whose serializer is not registered was skipped by Horizon, and its log named the
file. `mod_api::serde_json` works in a native mod. Not tried: how the textures and model look, the warning on the Mods
screen, and single player.

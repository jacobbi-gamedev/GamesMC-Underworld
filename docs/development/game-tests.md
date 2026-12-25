# Testing the running game

[`scripts/game_test.py`](../../scripts/game_test.py) starts a dedicated server with the mods, runs scenarios against it
and reports pass or fail. It needs Python 3.10 or newer and nothing else from the Python side.

**It does not run in CI.** The game needs files prepared from your own copy of Minecraft, and those must never be
published. CI only tests the runner itself, with a small stand-in for the game. Run the scenarios on your own machine
after a change to the native mod.

## What you need

1. Prepared resources, from [Running a mod in the game](running-in-game.md#once-prepare-the-game-files).
2. A run folder: `target\horizon-mod\native\ee172b7b26eb\run` in a
   [built package](running-in-game.md#build-and-stage-a-mod). The script can also build a staged package itself; see below.
3. `horizon-ctl`, only for scenarios with `control` steps.
4. **Your own consent to the [Minecraft EULA](https://www.minecraft.net/eula).** The person who runs the server must have
   read and accepted it. The script never assumes this: without `--accept-eula`, or `--eula-file` with an `eula.txt` in
   which you wrote `eula=true`, it stops before it starts anything. An agent passes the option only after the owner has
   agreed.

## Run

```powershell
python scripts/game_test.py --accept-eula --resources RESOURCES --run RUN tests/game/scenarios/underforge-starts.json
```

| Exit code | Meaning |
| --- | --- |
| 0 | Every scenario passed |
| 1 | A scenario failed; the report names the step and shows the last output |
| 2 | The run could not start: wrong arguments, no EULA consent, a mistake in a scenario or a failed build |
| 130 | Interrupted |

| Option | Variable | Meaning |
| --- | --- | --- |
| `--resources` | `UNDERFORGE_RESOURCES` | Prepared resources |
| `--run` | `UNDERFORGE_RUN` | Run folder |
| `--package` and `--horizon-mod` | `UNDERFORGE_HORIZON_MOD` for the second | Build this staged package first, with this `cargo-horizon-mod` program. It writes to the package folder. Set the build variables from [Running a mod](running-in-game.md#build-and-stage-a-mod) yourself |
| `--ctl` | `UNDERFORGE_HORIZON_CTL` | The `horizon-ctl` program |
| `--slow N` | | Multiply the time limits by N on a busy machine |
| `--work-dir` | | Where to make the temporary folders |
| `--keep` | | Keep the folders of passed scenarios. Those of failed ones are always kept, and the report says where |

## What a run does

Each scenario gets a new temporary folder with its own server, world, player folders and Horizon profile, and a free port
on 127.0.0.1. `HORIZON_*` variables of your own are not passed on. The server uses offline mode, so that players can
join without an account; it listens on this machine only.

First the runner waits for the server's `Done` line. Then it runs the steps in order and stops at the first failure. Last
it types `stop` and expects exit code 0. A scenario also fails if the server or a player crashes, panics or ends early, or
if a crash report appears. Other errors in the log do not fail it; use an `absent` step for those.

The runner stops only what it started, including after a failure, an error in the runner and Ctrl+C. On Windows this
also holds if the runner itself is killed. On Linux and macOS a killed runner leaves its game running.

## Write a scenario

A scenario is a JSON file:

```json
{
  "name": "Two players",
  "properties": {"level-type": "minecraft:flat"},
  "steps": [
    {"name": "the mod registers", "expect": "^Underforge: loaded"},
    {"join": "First"},
    {"join": "Second"},
    {"send": "list", "expect": "There are 2 of"},
    {"control": ["First", "state"], "expect": "\"player\"", "timeout": 60},
    {"leave": "First"}
  ]
}
```

`properties` adds to `server.properties`. The address, port and offline mode are fixed. `data_pack` names a folder,
relative to the scenario, that is copied into the new world as a data pack; use it for test data that must not ship. Each step has one action:

| Action | Passes when |
| --- | --- |
| `expect` | A server output line since the start matches the regular expression |
| `absent` | No line since the start matches, and none does while the step waits. `timeout` is that wait, 5 s by default |
| `send` | The console command was sent. With `expect`, a line printed after it must match |
| `join` | The server says that the player joined. The player is a headless client. With `"draw": true` it draws to a hidden window instead, which `click-slot`, `screen` and `screenshot` need; this takes a graphics card |
| `leave` | The server says that the player left. The client is stopped by force, as in a lost connection |
| `same` | A list of two or more views shows the same, asked again until it does. A view is `{"control": [PLAYER, ...], "find": REGEX}`, `{"send": COMMAND, "find": REGEX}` or `{"picture": PLAYER, "box": [X, Y, WIDTH, HEIGHT]}`. All `find` need the same named groups; the values of all matches are compared, and the report shows them. A picture needs `"draw": true` and compares every pixel of the box, so stop what moves first, for example with `tick freeze` |
| `restart` | Always `true`. The server stops as at the end of a run and starts again with the same world. Players are gone and must join again; `expect` and `absent` then see only the new output |
| `control` | `horizon-ctl` answers without an error. With `expect` it is repeated until the answer matches, so use that for questions only and not for actions. `click-slot` also takes an item id: the runner waits until the open window shows that item and clicks its slot. The client shows the clicked picture as carried until the server corrects it, so ask `inventory` for `"carried":null` too |

`timeout` is in seconds: 30 by default, 180 for `join` and for the start in `restart`. `name` appears in the report. A client's `screen` command hangs
without a window; the time limit then fails the step. `click-slot` is refused there. A player may still be loading after
`join`, so ask `state` for `"on_ground":true` before the first action. After a `tp` the server ignores clicks and turns the player
back until the client has accepted it, which takes longer on a busy computer. Pause, `look`, and let the server confirm
the direction before you click; `chain-loses-nothing.json` shows how.

For long periods use `tick sprint TICKS`. The console does not print when it ends: wait, then ask `tick query` for
`running normally`, as `bed-and-nap.json` does. The wait itself adds ticks at normal speed, so leave slack in both directions.

`wait` counts the client's ticks. A busy server skips ticks (`Can't keep up!` in its log): 250 of them once passed unseen in
a wait of 66 s. So wait for the middle between too early and too late, as `first-chain.json` does.

## Committed scenarios

| Scenario | Expected result |
| --- | --- |
| [`first-chain.json`](../../tests/game/scenarios/first-chain.json) | Passes in about 4 minutes: a player with an empty inventory makes everything from fibre to a placed light, in a new underground world. The console places and gives nothing |
| [`chain-loses-nothing.json`](../../tests/game/scenarios/chain-loses-nothing.json) | Passes: a full pack, a broken screen, a screen of a newer version, a closed window and a shared site |
| [`bed-and-nap.json`](../../tests/game/scenarios/bed-and-nap.json) | Passes in about 4 minutes: a player with an empty inventory makes a bed, hangs it on a cut face, takes two naps, eats one and teases the other into fibre. The console only hurries time and hunger |
| [`beds-lose-nothing.json`](../../tests/game/scenarios/beds-lose-nothing.json) | Passes: beds share a site without the screens, stop at eight, are late in rock that a treadle made loud, and keep their naps when they break, unload or see a restart |
| [`bench.json`](../../tests/game/scenarios/bench.json) | Passes: a bench is made by hand, placed, says that it has no recipes, and comes back when it is broken |
| [`bench-with-a-recipe.json`](../../tests/game/scenarios/bench-with-a-recipe.json) | Passes: a recipe from the data pack in [`packs/bench`](../../tests/game/packs/bench) is worked at the bench |
| [`underforge-starts.json`](../../tests/game/scenarios/underforge-starts.json) | Passes: the mod registers, sees the server start, and a player joins and leaves |
| [`underground-start.json`](../../tests/game/scenarios/underground-start.json) | Passes: arrivals and respawns in the [start area](../design/underground-start.md#in-the-game). Needs `--ctl` |
| [`underground-join.json`](../../tests/game/scenarios/underground-join.json) | Passes: a player joins a new underground world. The mod's part of the wait is a few seconds. See [Slow joins](#slow-joins) |
| [`power-line.json`](../../tests/game/scenarios/power-line.json) | Passes: a [power line](../design/power.md) makes, shares, unloads and survives a restart, and a player makes the parts, reads a line and moves a coil. Takes about four minutes. Needs `--ctl` |
| [`fluid-line.json`](../../tests/game/scenarios/fluid-line.json) | Adjacent dew and brine lines keep separate totals through pipe breaks, repairs and a restart. A player breaks and replaces a filled tank. Needs `--ctl` and a graphics card |
| [`machine-at-work.json`](../../tests/game/scenarios/machine-at-work.json) | Passes: a [beater](../design/machines.md) runs dry, unloads and restarts at work, fills up and stands between hoppers. Takes about six minutes |
| [`machine-and-players.json`](../../tests/game/scenarios/machine-and-players.json) | Passes: players make, place, share and break a beater. Takes about two minutes. Needs `--ctl` and a graphics card |
| [`second-machine.json`](../../tests/game/scenarios/second-machine.json) | Passes with a package from `python tests/content/second_machine.py FOLDER` only: a machine made of files alone works. Needs `--ctl` and a graphics card |
| [`bay-by-hand.json`](../../tests/game/scenarios/bay-by-hand.json) | Passes: warning, jam, clearing, two braces for their price, nine cuts |
| [`bay-by-treadle.json`](../../tests/game/scenarios/bay-by-treadle.json) | Passes: three rows, and a wait for a player's block |
| [`bay-by-cord.json`](../../tests/game/scenarios/bay-by-cord.json) | Passes: beats from rock, three strips, and a wait for something that hangs |
| [`bay-race.json`](../../tests/game/scenarios/bay-race.json) | Passes: two players cut, brace and trace the same bay at once |
| [`bay-safety.json`](../../tests/game/scenarios/bay-safety.json) | Passes: all eight bays are there; anchors stay, TNT opens nothing, a newer cord is refused, a bay without both anchors is plain rock |
| [`two-clients.json`](../../tests/game/scenarios/two-clients.json) | Passes: two players see the same beater, window and power line as the server has, also after one took something out and the other lost the connection. Takes about four minutes. Needs `--ctl` and a graphics card |
| [`client-input.json`](../../tests/game/scenarios/client-input.json) | Passes: too far, repeated, late and spectating [input](../design/client-input.md) gains nothing. Takes about four minutes. Needs `--ctl` and a graphics card |
| [`frozen-time.json`](../../tests/game/scenarios/frozen-time.json) | Passes: a stopped game time makes no power |
| [`deliberate-failure.json`](../../tests/game/scenarios/deliberate-failure.json) | **Must fail** with exit code 1 at `a line that never comes`. It shows that a broken expectation is reported |

The Windows 11 run on 2026-12-25 with Horizon `ee172b7b26eb` predates the fluid scenario. The other scenarios gave
the results above. `underforge-starts.json` took about 20 s. Two
players, `control` steps, `--package` and an interrupted run were also tried with the real game. A copy of the mod that
panicked when the server started was reported as a crash. Linux and macOS were not tried with the real game.

### Fluid conservation

The two lines touch along their length. Initially the tanks share 1,920 dew and 1,640 brine. A brine pipe
in the dew line must leave the far tank isolated. The dew pump fills only the near tank, adding 40.
After the repair, the dew tanks hold 980 each. With its own pipe broken, the brine line gains 180 in
the near tank. Repairing it gives 910 each. Both pumps are removed before the restart so that production
cannot hide a loss. The scenario reads all four tanks before and after the restart.

Finally the player moves a separate tank holding 317 dew next to a tank holding 99 brine. The scenario
checks the dropped item's data, both placed amounts and the absence of a spare tank in the inventory.

## Slow joins

Until [#88](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/88) a player could wait minutes to join an
underground world, or never get in. [Horizon drops chunks that it still needs](../api/horizon-worldgen.md#waiting-for-an-arriving-players-chunks),
so they were made again and again. The mod now holds them.

To provoke it, make the chunks slower: in a staged copy of the mod, let `build_terrain` in `start.rs` sleep for a random
time and print the chunk's position. Then compare a copy with and without the call of `player_joins` in `lib.rs`.
On 2026-12-25, one join for each row, "wait" being the time from the client's loaded resources to the join:

| Sleep for each chunk | Before: wait, chunks made | After: wait, chunks made |
| --- | --- | --- |
| none | 12.1, 13.4 and 17.9 s with three games at once; 710 to 971 | 1.1 s; 123 |
| up to 200 ms | 46.9 s; 2,647 | 5.5 s; 96 |
| up to 600 ms | 35.6 s; 734 | 5.3 s; 96 |
| up to 3 s | no join within 540 s; 3,401 | 14.5 s; 88 |

About 90 to 125 different chunks are needed. Before, single ones were made up to 139 times; after, each was made once.

With the fix and no sleep, twenty joins in a row on a busy machine, each in a new world and two at a time, took 29 to
56 s each. Of that, 1.4 to 5.4 s was the wait and the rest was the client starting. While other programs kept the disk
busy, a client once needed 171 s to start; that is not this fault, and `--slow` helps.

## Test the runner

```sh
python -m unittest discover -s tests/game
```

This takes about half a minute and needs no game. CI runs it on Linux and Windows.

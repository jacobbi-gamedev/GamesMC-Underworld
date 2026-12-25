# Cost of ticking block entities

Measured in the game on 2026-12-25 with [`mods/bench-block-entities`](../../mods/bench-block-entities/src/lib.rs).

## Result

Whole server tick in milliseconds, 160 ticks per row. A tick has a budget of 50 ms.

| Block entities | Saves data every tick | Mean, run 1 | Mean, run 2 | 95th percentile (worse run) | Longest (worse run) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 0 | - | 1.125 | 1.129 | 1.334 | 1.630 |
| 100 | no | 1.190 | 1.174 | 1.360 | 1.766 |
| 100 | yes | 1.270 | 1.261 | 1.472 | 1.770 |
| 1,000 | no | 1.974 | 1.958 | 2.262 | 3.340 |
| 1,000 | yes | 2.693 | 2.732 | 2.928 | 4.348 |
| 10,000 | no | 9.124 | 9.255 | 9.779 | 13.224 |
| 10,000 | yes | 16.970 | 16.916 | 17.754 | 18.905 |

Above the empty world that is about **0.8 µs** for each block entity that ticks without saving, and about **1.6 µs** for one
that saves a changed number. The benchmark counts its own calls: every placed block entity ticked exactly once a tick.

## What it means for machines and networks

- Ticking thousands of block entities is affordable. The work a machine does will cost more than being called.
- Answer `BlockEntityTickReply::Unchanged` when nothing changed. It halves the cost here.
- Let one network owner do the work for its cables and pipes, and give those no ticking block entity.

## Conditions and limits

- Core i7-10750H, 32 GB RAM, Windows 11 Home 10.0.26300; ordinary desktop programs were open.
- Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`, the SDK's prebuilt release game, Minecraft 26.4.1.
- Single player without a window, one player, `--test-terrain`, 16 force-loaded chunks, a fresh world for each run.
- The saved data is one number. Inventories and larger data will cost more.
- Not measured: a dedicated server, several players, sending changes to clients, saving the world, a slower CPU, Linux.

## Repeat it

Build and start the mod as in [running a mod in the game](../development/running-in-game.md), with a new world name. It
needs no input: about 85 s after the start it has printed seven `uf_bench:` rows and `uf_bench: done`. Each step ignores 40
ticks and then measures 160, from the start of `server_tick` to its end.

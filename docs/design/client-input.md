# Client input

A changed client can send anything. This page lists every way in which something from a client reaches our mod, what
refuses it, and how that is known. It describes Horizon `ee172b7b26eb` and the mod on 2026-12-25. Add a row with every new
block, window, message or command.

How it is known: **game** is [`client-input.json`](../../tests/game/scenarios/client-input.json) or another
[scenario](../development/game-tests.md) on a dedicated server; **test** is an adapter test with a simulated host;
**read** is from the source alone.

## What the game checks first

All **read**, in Horizon's server code:

- A click on a block needs the usual reach plus one block, a point inside that block, and a player who is alive and has
  accepted the last teleport. Breaking checks reach as well.
- A click in a window needs the number of the window that is open now. In windows with real slots, such as the
  beater's, the game also refuses spectators, players who walked off and slots that do not exist.
- **In a window that a mod draws, it checks the window number only.** Slot, button, mode and spectators are ours to check.
- More than 400 packets from one player in a tick end the connection.

## What we check

| Input | What we do with it | Too far, forged, repeated, late |
| --- | --- | --- |
| Use a reed | Progress counts the server's ticks between clicks; a gap or another reed starts again | Short clicks give nothing (game). The reach is the game's (read) |
| Use a screen or a bed | Gives what the server counted, once | Two players at once: one gets it, the other nothing (game, earlier trial) |
| Use a heel or a bench, or an item with hand recipes | Opens a window with recipes the server chose | From afar the window opens, closes a tick later, and makes nothing (game) |
| Click in a work window | The click has only a picture's number. It must be this player's open window, a picture that exists, and a normal or shift click. Ingredients are checked at the click and again when the work ends; distance (8 blocks) and the station every tick | Wrong slots, modes, windows and players (test). Repeated clicks do not speed work up or make more (game). A click after closing (test); closing ends the work (game). Spectators (game) |
| Click in a beater's window | The game moves the items; each slot takes only what its recipe needs | Players at the same product (game). Nothing goes into the output slot by hand (tried by hand) |
| Hold at a treadle, with or without a bay | A full stroke also makes the rock loud. A new stroke at the same place starts its time again, and strokes do not add up | The time and the tool are checked at every click, the reach by the game (read) |
| Eat a nap | The game eats it. A click on a block of ours does not start eating | Tried in `bed-and-nap.json` (game) |
| Use a line, pump, pipe or tank | Only reads and answers | Changes nothing (read) |
| Hold at an anchor, a treadle, or rock with a cord; join braces with a cord | Time counts as at the reed. The finished step waits in a queue with one place for each player | When its turn comes, the server checks again that the player is there, within 8 blocks, with the tool and the price. From 12 blocks nothing is built or paid (game). Two players at one bay (game, `bay-race.json`) |
| Break rock, an anchor or a brace of a bay | Cancelled, and becomes such a step | As above |
| Place or break in the start area | Refused there | Game, `underground-start.json` |
| Place a filled coil, tank or beater | The contents come from the server's own item | A creative player can make any item, as everywhere in the game. Data that does not fit is left alone (test) |
| Message `underforge:questbook` | "Show" or "claim this quest". It names no player, amount or progress; the server uses its own | Forged, unknown and repeated claims, and claims after two reconnects (test). Three claims in a row on a dedicated server paid once (tried by hand) |
| `/underforge power`, `/underforge machines` | Counts only | Needs operator level 2; others get "Unknown or incomplete command" (game for `power`) |

## Found and closed

- **A spectator could work.** Somebody who changed to spectator mode with a work window open could still make things from
  their pack. The window now takes no click from a spectator, and work ends.
- **A stopped clock made power.** `/tick freeze` stops the game time, but the server goes on. If the time stood at a full
  second, a line made a second's worth of power in every tick. Only an operator can do this.
  [`frozen-time.json`](../../tests/game/scenarios/frozen-time.json) steps through a second.

## Known and left open

- **Several hands at once.** The strokes at a reed, the hold at a bay and the work in a window are timed separately. The
  real client cannot use blocks while a window is open; a changed one could do all three at once. It gains the time of the
  other work, but still pays every price and each takes its full time. Found by reading, not tried. Closing it means one
  shared record of what a player is doing.

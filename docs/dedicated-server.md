# Running a server with Underforge

For somebody who wants to host a world for a few friends. Underforge has no release yet, so you build the package
yourself. Everything here was tried on Windows 11 with Horizon `ee172b7b26eb` and Minecraft 26.4.1, server and clients on
one computer. [What was not tried](#what-was-not-tried) is listed at the end.

The game program is also the server. Server and players use the same program and the same mod.

## Install

1. [Prepare the game files](development/running-in-game.md#once-prepare-the-game-files) from your own copy of Minecraft.
   This page calls that folder `RESOURCES`. Never pass it on.
2. [Stage the package](development/native-staging.md) and [build it](development/running-in-game.md#build-and-stage-a-mod).
   Run `build` and then `run -- --help`. That leaves `target\horizon-mod\underforge.hmod`, our mod as source, and the
   folder `target\horizon-mod\native\ee172b7b26eb\run`. Note the commit (`git rev-parse HEAD`) and the checksum
   (`Get-FileHash underforge.hmod`) for your players.
3. Make an empty folder for the server and put a copy of `run` in it as `game`. Beside it make a folder `server` for the
   world and the settings:

   ```text
   game\      the program and the mod; replaced as a whole by an update
   server\    the world, settings and player lists; this is what you back up
   ```

4. Start it once in the folder `server`:

   ```powershell
   ..\game\horizon-client.exe --resources RESOURCES --dedicated --nogui
   ```

   It writes `eula.txt` and `server.properties`, says that you need to agree to the EULA, and ends.
5. Read the [Minecraft EULA](https://www.minecraft.net/eula). If you agree, change `eula=false` to `eula=true` in
   `eula.txt` yourself. No script of ours does this for you.
6. Set these lines in `server.properties` **before** the next start, because the world is made then:

   | Line | Why |
   | --- | --- |
   | `level-type=underforge\:underground` | The underground world. The file has `minecraft\:normal`, which has no start area. A world keeps the type it was made with; changing the line later does nothing to it |
   | `spawn-protection=0` | The file has `16`. As soon as the server has an operator, that stops everybody else from using the reed and the heel, and the game cannot be started: "-3, 33, -5 is under spawn protection". Underforge protects the start area itself |
   | `server-ip` | Empty means every network this computer is in. `127.0.0.1` keeps the server to this computer |
   | `white-list` | The file has `true`: nobody can join until you add them |

## Start and stop

Start it with the same command. It is ready at `Done`; look for this line as well, or the world has the wrong type:

```text
Underforge: the Overworld is underground
```

The first start of a new `game` folder is slow, because the game builds a cache: 28 s on a quiet computer, over three
minutes on a busy one. Once, when several builds and games ran beside it, the server then took over 60 s for one tick and
its watchdog ended it; the world was unharmed, and it did not happen again. If a slow computer does this, start it again
or raise `max-tick-time`. Then type in the server's window:

| Command | Effect |
| --- | --- |
| `whitelist add NAME` | Lets that player join. It looks up the real account of that name |
| `stop` | Saves and ends. Do not close the window instead |
| `underforge power`, `underforge machines` | Counts of lines and machines. Operators only, when typed by a player |

For a test on your own computer without accounts, set `server-ip=127.0.0.1`, `online-mode=false` and `white-list=false`. The
whitelist holds real accounts and refuses the same names without one. Never open such a server to others: anybody can join
under any name.

## Players

**Do not pass on your `game` folder.** It holds Horizon's program, which [we do not
distribute](decisions/0007-pack-distribution.md); keep it on your computer. Each player builds their own instead:

1. Prepare their own game files, get Horizon at `ee172b7b26eb`, and check out **the commit that you name** of this repository.
2. Stage and build as in [Install](#install), step 2.
3. Compare the checksum of `underforge.hmod` with yours. If it differs, the mods differ: do not join. A matching checksum
   shows that the source is the same, not that it is safe; native code runs with the player's own rights.

Then, in their own `run` folder, with the address and port of your server:

```powershell
.\horizon-client.exe --resources RESOURCES --game-dir PLAYER --server ADDRESS:25565 --name NAME
```

`PLAYER` is a folder of their own for settings. This was tried on a server without accounts only.

| The player has | What happens |
| --- | --- |
| The same version of Underforge | Joins |
| Horizon without Underforge | Refused: "This server needs the mod underforge. Install it or turn it on to join." |
| Another version of Underforge | Refused: "Your mods don't match this server's. underforge (server 0.1.0, yours 0.1.1)" |

The game compares version numbers, not files. Until there are releases every build is called 0.1.0, so two different builds
may be let in together and disagree. That was read in Horizon's source and not tried. This is why the checksum matters.

After a lost connection a player joins again and sees what the server has. Machines and lines go on while somebody is near
them. When the last player has been gone for a minute the whole server pauses; `pause-when-empty-seconds` sets that.

## Back up

Stop the server and copy the folder `server`, **without** `.horizon-cache` in it. That folder is made again at the next
start and has links into `RESOURCES`; a copy that follows them grows by gigabytes. To go back, stop the server, put the
folder aside, and put the copy in its place.

```powershell
robocopy server backup-1 /E /XJ /XD .horizon-cache
```

`robocopy` ends with a code below 8 if all went well.

## Update

1. Stop the server and back up.
2. Put `game` aside and put the new `run` in its place, as a whole. Never mix files of two builds.
3. Start and look for the two lines above. Tell the players the new commit and checksum; each builds again.

If it fails, bring back the old `game` **and** the backup together. A world that a newer version has saved may hold data that
an older one does not understand. Underforge then leaves such a block alone.

## Without the mod

A server without Underforge does not open such a world: it says `Mods are missing` and ends without changing it. With
`--allowMissingMods` an underground world does not start either; the game crashed, because the world's own dimension type
is missing. Bring the mod back.

## What was not tried

- The checksum on two computers. Two builds of one commit on the same computer gave the same one
- Players with accounts (`online-mode=true`), the whitelist with them, and a server that others reach over a network.
  All clients were on the same computer. Nothing here opens a firewall or a router
- Playing in a normal window: the test clients drew to hidden ones
- An update between versions that save different data
- Linux and macOS
- Horizon's own tools around the server: `horizon-server` with its backups while the server runs, and the launcher's server export
- Many players, or a server that runs for days
- Players who use the original Minecraft instead of Horizon

What a client may send, and what the server does with it, is in [Client input](design/client-input.md). The
[game tests](development/game-tests.md) `two-clients.json` and `client-input.json` check a server by themselves.

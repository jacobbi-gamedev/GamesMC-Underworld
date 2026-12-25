# Running a mod in the game

These steps ran on Windows 11 on 2026-12-25 with Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84` and Minecraft
26.4.1. The game started without a window, in a single-player world. A windowed game and a dedicated server were not tried.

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

Work on a copy of the mod outside this repository, because the tool adds an SDK folder of its own. Set
`HORIZON_HOME`, `HORIZON_LAUNCHER_HOME`, `XDG_DATA_HOME` and `XDG_CONFIG_HOME` to scratch folders to keep your normal
Horizon profile untouched, and `HORIZON_TELEMETRY_URL=off` to send no telemetry.

The Windows SDK needs Rust 1.99.1 for `x86_64-pc-windows-gnu`: point `HORIZON_RUSTC` and `CARGO` at that toolchain. Linking
also needs `dlltool` **and** `as` on `PATH`, from a MinGW-w64 toolchain. Rust ships `dlltool` alone, and then the build
stops with `dlltool.exe: CreateProcess`.

```powershell
cargo-horizon-mod.exe horizon-mod build
cargo-horizon-mod.exe horizon-mod run -- --help
```

The second command copies the game, the mod and `native-mods.json` to
`target\horizon-mod\native\ee172b7b26eb\run`, prints the game's options and exits. Repeat it after each change.

## Run

```powershell
.\horizon-client.exe --headless --developer-single-player --resources RESOURCES --game-dir SCRATCH --world Test --test-terrain --no-pause
```

`--developer-single-player` needs no account and refuses servers. A native mod has no `log` crate in the SDK, so our mods
write to standard error with `eprintln!`. A game without a window does not stop by itself, and `--world-frames` does not
end it either. Stop that process, or drive it with `horizon-ctl`.

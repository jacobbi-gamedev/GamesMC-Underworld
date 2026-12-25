# Horizon toolchain

How to get and build the Horizon revision Underforge is developed against. The result below comes from one Windows
machine on 2026-12-24.

## Pinned revision

| Item | Value |
| --- | --- |
| Repository | <https://github.com/horizon-rust/horizon> |
| Commit | [`ee172b7b26ebc080a62d0914363e5e3c4de68c84`](https://github.com/horizon-rust/horizon/tree/ee172b7b26ebc080a62d0914363e5e3c4de68c84) |
| Published as | Nightly 2026-12-24, short id `ee172b7` |
| Mod SDK | [`sdk-ee172b7b26ebc080a62d0914363e5e3c4de68c84`](https://github.com/horizon-rust/horizon/releases/tag/sdk-ee172b7b26ebc080a62d0914363e5e3c4de68c84) |
| Minecraft version | 26.4.1 |

This commit was chosen over the newest one because it has a published mod SDK. Native mods are built against the SDK of
an exact build, so a commit without one is of little use to us. The SDK's Windows files are for the GNU target
(`x86_64-pc-windows-gnu`) and include a server variant. The engine itself is built here for MSVC.

To move the pin, choose a commit that has an `sdk-<commit>` release, repeat the build, and update this page in the same
pull request.

## Tools

| Tool | Version used | Notes |
| --- | --- | --- |
| Windows | 11 Home, 10.0.26300, x64 | |
| Rust | 1.100.1, `x86_64-pc-windows-msvc` | Horizon states 1.95 as its minimum and has no `rust-toolchain` file |
| Visual Studio | Community 2022, 17.14 | MSVC 14.44.35207 and Windows SDK 10.0.26100.0 are the newest installed |
| Git | 2.55.0 | |

CMake, Ninja, Clang and Java were not on `PATH`. Preparing the game files is a separate step that needs JDK 25; see
[Not done](#not-done).

## Commands

Keep the checkout **outside** this repository, on a short path. In PowerShell, from an empty folder:

```powershell
git init
git config core.longpaths true
git remote add origin https://github.com/horizon-rust/horizon.git
git fetch --depth 1 origin ee172b7b26ebc080a62d0914363e5e3c4de68c84
git checkout --detach FETCH_HEAD
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo build --locked --offline -j 8 --profile fast -p horizon-game -p horizon-prepare -p horizon-server -p cargo-horizon-mod
```

- `fast` is Horizon's own profile for iteration: optimized, without LTO. Its releases use `release`.
- `-j` limits parallel crates. Lower it when memory is short.
- Programs are written to `target\fast`.

## Result on Windows

**All four programs built.** The tools and server program print their usage. The game program compiled on a separate
single-job run (#48). It has not been started.

| Package | Program | Result |
| --- | --- | --- |
| `cargo-horizon-mod` | `cargo-horizon-mod.exe` | Built; prints its usage |
| `horizon-prepare` | `horizon-prepare.exe` | Built; prints its usage |
| `horizon-server` | `horizon-server.exe` | Built; prints its usage. It hosts a separate engine program, so no server was run |
| `horizon-game` | `horizon-client.exe` | Built and verified the output file (213,940,736 bytes) |

Machine: Core i7-10750H (12 threads), 32 GB RAM, 37 GB commit limit, checkout on an external USB disk. Another program was
using about 13 GB at the time.

| Attempt | Outcome |
| --- | --- |
| All four packages, `-j 8` | Stopped after 1,913 s with 0.9 GB of commit left, while compiling `horizon-gameplay` and `horizon-chunk-native` together |
| The same, resumed with `-j 1` | Both crates finished. Stopped after 464 s with 1.3 GB left, in `horizon-client`; the compiler process had reached 5.6 GB and was still growing |
| `horizon-server` alone, `-j 4` | Finished in 748 s, with the crates from the earlier attempts reused |

Both stops were deliberate to protect other programs from memory exhaustion.

Cloning took about 100 s and downloading the crates about 60 s. `target` held 12 GB after these builds.

### Single-job game build (#48)

On 2026-12-24 a fresh checkout of the same pin on the Windows system drive, with dependencies already fetched,
completed with Rust 1.99.1 MSVC on the same CPU and 32 GB RAM. Cargo reported **90 min 17 s** and exited with code 0.

```powershell
cargo build --locked --offline -j 1 --profile fast -p horizon-game
```

Polling the compiler processes under Cargo about every two seconds gave a **peak private allocation of 8.24 GiB**
and a **peak working set of 7.57 GiB** for individual processes. These are maxima across the build, not a sum
across processes. Short private allocation spikes between samples can be missed. System commit headroom stayed
above 9.75 GiB at every sample, so the 3 GiB stop threshold never triggered. Leave room for other applications
when repeating the build.

Building mods does not depend on this: Horizon compiles native mods against the prebuilt SDK, not against a source build.

## Not done

- **This source build of the game was not started.** The SDK's prebuilt game was: see
  [running a mod in the game](running-in-game.md). Starting it needs prepared resources, which Horizon makes from a legally owned copy of Minecraft
  26.4.1, the matching server jar and JDK 25. See
  [Run from a checkout](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/native-client.md#run-from-a-checkout).
- The `release` profile, Horizon's own tests, Linux and macOS.

Prepared resources, the checkout and anything built from it are never committed here.

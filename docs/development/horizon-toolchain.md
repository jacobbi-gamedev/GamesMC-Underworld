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

**Partly built.** The tools and the server program compile and start. The game program `horizon-client` is not built yet,
because the machine ran out of memory. No compiler error was seen.

| Package | Program | Result |
| --- | --- | --- |
| `cargo-horizon-mod` | `cargo-horizon-mod.exe` | Built; prints its usage |
| `horizon-prepare` | `horizon-prepare.exe` | Built; prints its usage |
| `horizon-server` | `horizon-server.exe` | Built; prints its usage. It hosts a separate engine program, so no server was run |
| `horizon-game` | `horizon-client.exe` | **Not built.** Stopped in the crate `horizon-client`, the largest one |

Machine: Core i7-10750H (12 threads), 32 GB RAM, 37 GB commit limit, checkout on an external USB disk. Another program was
using about 13 GB at the time.

| Attempt | Outcome |
| --- | --- |
| All four packages, `-j 8` | Stopped after 1,913 s with 0.9 GB of commit left, while compiling `horizon-gameplay` and `horizon-chunk-native` together |
| The same, resumed with `-j 1` | Both crates finished. Stopped after 464 s with 1.3 GB left, in `horizon-client`; the compiler process had reached 5.6 GB and was still growing |
| `horizon-server` alone, `-j 4` | Finished in 748 s, with the crates from the earlier attempts reused |

Both stops were made on purpose by a script that watched free memory, so that other programs would not fail. To finish the
build, close other large programs first and use `-j 1` for the last crates. How much memory `horizon-client` needs is
not known, only that it is more than 5.6 GB for one process.

Cloning took about 100 s and downloading the crates about 60 s. `target` held 12 GB after these builds.

Building mods does not depend on this: Horizon compiles native mods against the prebuilt SDK, not against a source build.

## Not done

- **The game was not started.** That needs prepared resources, which Horizon makes from a legally owned copy of Minecraft
  26.4.1, the matching server jar and JDK 25. See
  [Run from a checkout](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/native-client.md#run-from-a-checkout).
- The `release` profile, Horizon's own tests, Linux and macOS.

Prepared resources, the checkout and anything built from it are never committed here.

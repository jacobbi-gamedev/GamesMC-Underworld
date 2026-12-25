# Staging the native package

From a clean checkout, pick a **new directory** in a private, existing parent outside
the repository. Run the following from the root with Python 3.10+ and the workspace
Rust toolchain. Substitute your own destination for the last argument.

```sh
cargo test --locked --workspace
python -m unittest discover -s tests/staging
python scripts/stage_native.py ../underforge-stage
```

[The staging script](../../scripts/stage_native.py) reads twenty-nine allowlisted source and manifest files.
The questbook client and server share the quest engine and generated table under `src/quests/`.
It copies the two manifests and the adapter's ten files from `mods/underforge`. ModCore's
`lib.rs` becomes `src/modcore/mod.rs` alongside `id.rs` and `registry.rs`.
The content crate becomes `src/content/mod.rs` with its definitions, generated
tables, loader, recipe reader and yield rules. The terrain crate becomes `src/terrain/mod.rs` and the networks
crate `src/networks/mod.rs` alongside `grid.rs`. The machines crate becomes `src/machines/mod.rs`. The expansion crate becomes
`src/expansion/mod.rs` with `ledger.rs`. Under `data/underforge/` include JSON, and under `assets/underforge/`
include JSON and PNG. The only file from another namespace is the `world_preset/normal` tag,
which adds our world type to the game's list. Preserve their paths and bytes. Use only reviewed project
resources with [recorded origins](../design/provenance.md).
All bytes come from the same checkout as the workspace tests. The adapter
fills the registry from the generated tables at registration, and names and leaves out
definitions it cannot use. The game itself reads the block and item files under `data/`.

Staging never follows dependency paths. It checks both manifests against the
reviewed templates, rejects links and unexpected files in the source folders,
and ignores authored `definitions/` outside the Rust module tree. Keep the
checkout stable during staging. The module checks catch layout mistakes.
They are not a Rust parser or a substitute for reviewing source code.
To add a module, update the map, module declarations and tests together.
Never package the workspace lockfile, generated SDK directory, binaries or game data.

## Checking the build route

Use the [pinned Horizon tools](horizon-toolchain.md) inside a disposable staged copy
for `cargo horizon-mod check`. It can populate `.horizon/`. Use another fresh
destination for release inputs. The offline test compiles a probe with the staged
engine-independent modules and checks two clean runs for identical files.

For this package alone the [launcher decision](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/launcher/src/native_mods/prebuilt.rs#L747-L772)
selects `api`. The only dependency is `horizon-mod-api` at its SDK path, there
are no Cargo features, and [changes_game](https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/index/native.rs#L165)
finds no engine edits or internals. On a new pin verify these conditions again.
The launcher chooses one route for the entire set of installed mods, so an
additional mod can change the result. The package also [loads in the game](running-in-game.md).

## Exercising the adapter without a game

Run `python scripts/test_adapter.py` from the root with the pinned CLI and
Rust toolchain. Pass `--sdk PATH` to reuse a matching `.horizon/sdk/api`
folder. In this mode verify the revision yourself. Cargo may need registry
dependencies. The script adds the SDK testing feature and integration tests
only to a disposable copy. The release manifest stays unchanged.

Two modules exercise the same catalog builder as the registration hook.
Tests check stable ordering and duplicate diagnostics with both origins.
The [server fixture](../../tests/native/authority.rs) uses Horizon FakeHost.
Only the next sequence from the owner may advance a saved counter. Restoring
version 1 preserves replay protection. An unknown version must survive
unchanged and produce no notification.

The [chain fixture](../../tests/native/chain.rs) checks that making and giving items
never loses or doubles any, that saved sources of another version are not read, and
that the shared recipe files are judged as in the repository.

The fixture starts after dispatch and uses a single level holder. It does not
test packet delivery, isolation between holders or crash recovery on a live server.

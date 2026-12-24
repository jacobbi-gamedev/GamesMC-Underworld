# 0011: Write content as versioned JSON and compile our own definitions in

- Status: Accepted
- Date: 2026-12-24
- Task: #14

## Context

Content should be data that a contributor can edit and CI can check. Horizon already has formats for part of it.
[ADR 0009](0009-modcore-boundaries.md) ships one native mod with no registry dependencies, whose registration must match on
client and server. These facts were read from source at `ee172b7b26ebc080a62d0914363e5e3c4de68c84`:

1. A native package [carries `assets/` and `data/`][data] like a content mod, and the game loads them. So blocks, items and
   menus can be plain Horizon files.
2. Block, item and menu files [refuse unknown fields][deny], and `data/<id>/horizon/` [refuses unknown folders][folders].
   We cannot extend those files or put ours beside them.
3. Block entity types are declared during registration, which has [no `Host`][phases]. Package files can only be read
   [through the host][resource] or a [reload listener][data], which is too late. Data from `data/` can also be replaced by a
   world's data pack, and a client may not have it.
4. Under `src/` a package may hold [only `.rs` and `.toml`][package], and build scripts are refused. Horizon's guide says to
   [generate Rust source for embedded tables][embedded].
5. The API re-exports [`serde_json`][serde], and its own examples [use it][serde-use] as `mod_api::serde_json`. JSON can be
   parsed in the game without adding a dependency.
6. A recipe's `type` names a serializer. A mod can [register its own][serializer]; one that refuses a file makes the game
   [log the file and reason and skip it][decode].
7. A vanilla shapeless recipe holds [1 to 9 single items][nine]. Most of our recipes need more. Horizon's own `machine/`
   format has [no input amounts][machine] and allows random outputs.

## Decision

The fields and validation rules are in [the format page](../api/content-format.md).

**Three kinds of file.**

| Kind | Files | Reaches the game as |
| --- | --- | --- |
| Plain Horizon | Blocks, items, menus, loot, tags, assets | The same files; Horizon reads them |
| Our recipe type in Horizon's folder | `data/underforge/recipe/*.json`, type `underforge:work` | The same files; Horizon loads them, our serializer decodes them |
| Our definitions | `definitions/` in `mods/underforge/`: machines, sources, tools, rules, later quests | Generated Rust |

**Parsing.** A Python script, using only the standard library, validates everything and turns `definitions/` into one Rust
source file of static tables in `crates/content`, with ids only as string literals. It is committed, and CI fails if generating it again
gives a different result. The game therefore never parses our definitions. Recipes are decoded in the game with
`mod_api::serde_json`, only inside the native adapter. It converts the JSON into a small value type of our own, and the
content crate checks that, so the pure crates need no JSON library and no Horizon.

Python fits because the repository's tools and CI already use it, it adds no dependency, and it can report repeated keys
and tell `2` from `2.0`. The price is that recipe rules exist twice, in Python and in Rust. One shared set of good and bad
recipe files must be run through both.

**Versions.** Each of our files has an integer `format`. It goes up when an old file would be read wrongly or refused; a new
optional field does not raise it. The PR that raises it converts every file, so the repository holds one version and the
game carries no migrations for definitions. A recipe with another version, for example from an old data pack, is refused
with both numbers in the message. Plain Horizon files have no version of their own: they follow the pinned revision and are
rechecked when the pin changes. Saves store ids, never definitions, so a shipped id is not renamed or reused. A rename
needs its own task with a tested save migration.

**Unknown fields** are errors everywhere. An ignored typo would silently change the balance.

**References and order.** All files are read before any reference is resolved, so order never matters. Tables are sorted by
id. In the game: generated tables fill the ModCore registry, the registry is frozen, block entity types are registered,
Horizon loads blocks and items, then recipes. Recipes are resolved against the frozen registry again after each reload.

**Bad files.** In CI every error is listed with file and field, and the check fails. In the game:

| Problem | Result |
| --- | --- |
| One of our definitions is invalid | It and whatever refers to it are skipped. The adapter names each with [`cx.warn`][warn]: the log keeps the first 16, the Mods screen shows the first |
| A recipe is invalid | Skipped; the log names it |
| A Horizon block, item or menu file is invalid | Horizon [drops all content of the mod][refused], but the code may still run. We cannot soften this, so CI must catch it, and the adapter must keep its features off when its blocks are missing |

ADR 0009 rejects conflicting definitions. For a duplicate id that means that neither definition is used and both origins
are named.

**Client and server.** Definitions are compiled into the mod on both sides. When a player joins, Horizon compares
[ids and versions, not package contents][modlist]. So every release that changes content raises the mod version, and the
generator also writes a SHA-256 fingerprint of all parsed content. Our first payload at join must compare fingerprints and
refuse a mismatch. The server sends `underforge:work` recipes to clients through Horizon's [recipe sync][sync]. The
server's data always decides; clients only display.

**Not proven yet.** Nothing here has run in the game. #16 and #22 must show that a native package's block and item files
load, that `mod_api::serde_json` works on the launcher's small `api` build route, that a bad recipe is skipped, and that
warnings are shown. #35 must test the fingerprint and recipe sync with two clients.

## Alternatives

- **Read our definitions through Horizon's host or a reload listener.** No generated code, and changes without a rebuild.
  Rejected because of fact 3. Reconsider for definitions that registration does not need.
- **Our own JSON parser with embedded text.** It would work at registration, but we would maintain a parser to read text
  that never changes after the build. It also needs the JSON wrapped in Rust source, because of fact 4.
- **`serde_json` as our own dependency.** ADR 0009 forbids it, and it would force the larger SDK download.
- **Compile recipes in too.** One path instead of two, but we would lose Horizon's reload, sync, data pack overrides and
  skipping of bad files.
- **Generate with a Rust tool.** Recipe rules would exist once. It needs a JSON crate in the workspace and a build before
  content can be checked. Reconsider if the two sets of rules drift apart.
- **Write definitions directly in Rust.** Simplest to load, but #32 and contributors need data they can read without
  compiling.
- **Horizon's `machine/` files.** Rejected because of fact 7.

## Consequences

- Content is checked without the game or Rust, and mistakes are found before they ship.
- Changing a machine, source, tool or rule needs the generator and a rebuild. Two branches that change definitions can
  conflict in the generated file; generate it again instead of merging it by hand.
- Server owners can change recipes with a data pack, but not machines or rates.
- #27 must provide a way to make things in hand, because the vanilla grid cannot hold these recipes.
- The staging step (#54) must include the generated file and leave out `definitions/`.

[data]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/03-data-files.md
[embedded]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/03-data-files.md?plain=1#L26-L30
[package]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/native-mods/03-data-files.md?plain=1#L32-L40
[deny]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L653
[folders]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L2012-L2015
[phases]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/load-phases.md?plain=1#L19
[resource]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/host/resources.rs#L8-L20
[serde]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/exports/serde_json.rs#L1
[serde-use]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/examples/wasm-hello/src/lib.rs#L68
[serializer]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/parts/recipe_serializers.rs#L3-L17
[decode]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/crafting/mod_kinds.rs#L77-L106
[nine]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/crafting/ingredient/components.rs#L451-L458
[machine]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-package/src/content.rs#L1523-L1583
[warn]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/concepts/registration-and-diagnostics.md?plain=1#L16
[refused]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-client/src/game/modding/mods/mod.rs#L933-L940
[modlist]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/docs/modding/src/how-to/content-mods.md?plain=1#L199-L218
[sync]: https://github.com/horizon-rust/horizon/blob/ee172b7b26ebc080a62d0914363e5e3c4de68c84/crates/horizon-mod-vocab/src/hooks/notes.rs#L2246

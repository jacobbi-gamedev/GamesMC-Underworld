# 0005: Separate Underforge licensing from Horizon redistribution

- Status: Proposed
- Date: 2026-12-24
- Task: #2

## Context

At [90d62fb](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/README.md), Horizon identifies original work as LGPL-3.0-or-later.
The [mod API](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/crates/horizon-mod-api/Cargo.toml) inherits the
[workspace licence](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/Cargo.toml). The older [MIT grant](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/LICENSES/MIT.txt)
covers eligible historical code. Verify the exact file history and
[third-party exceptions](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/THIRD_PARTY_NOTICES.md) before relying on it.
Keep copyright and permission notices with substantial MIT copies. Recheck at the build pin.

## Decision

Propose a source-only pack for the first release. The owner chooses terms for original work
in [issue 2](https://github.com/jacobbi-gamedev/GamesMC-Underworld/issues/2).
Merging this proposal grants no licence. Before distribution, confirm contributor rights,
record each component's origin and licence, and inspect the actual archive and dependencies.
Keep Minecraft files out of the repository and pack. Players supply their own legal installation.

### Native mods

A separately written application using the interface can have its own terms under
[LGPL v3 §§0, 3–4](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/LICENSE). Prefer distributing just our Rust sources and
manifest for local compilation against a separately installed engine. Check generated code,
macros and bundled dependencies for copied material. A plugin filename alone cannot establish
the legal boundary. Refer ambiguous cases for legal review before shipping.

For a distributed combined binary, identify Horizon prominently, include LGPL and GPL texts,
and include the library attribution and directions to those texts wherever runtime copyright
notices appear. Allow library modification and reverse engineering to debug those changes.
Verify one §4(d) route for each target:

- Supply Minimal Corresponding Source and Corresponding Application Code with the build tools,
  scripts and permissions needed to relink with a changed library. Test rebuilding from the release.
- Or demonstrate runtime use of a user-installed shared library that can be replaced by an
  interface-compatible modified build. A dynamically loaded mod may itself contain static Rust code.

Provide installation information when §4(e) and GPL §6 require it.

### Engine changes

Prefer upstream fixes. Track each local patch against a revision with its author, date,
purpose and build steps. Treat patches containing covered code as covered. Preserve notices,
mark changes and dates, and keep modified Horizon under LGPL-3.0-or-later under this proposal.
Respect LGPL §2 for facilities that depend on application callbacks or data, including meaningful
fallback operation when absent. Check the original terms of separately licensed files.

For engine binaries we distribute, publish the exact corresponding source including patches,
build and installation scripts alongside the download at no extra charge under
[GPL v3 §§4–6](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/LICENSES/GPL-3.0.txt) as incorporated by the LGPL.
A patch alone or a moving upstream branch is insufficient for this route.

## Alternatives

- [MIT](https://opensource.org/license/mit) for original code permits proprietary reuse with
  notices and imposes no general duty to publish changes.
- [LGPL-3.0-or-later](https://opensource.org/license/lgpl-3-0) for our libraries keeps distributed
  library changes available under reciprocal terms while allowing applications under other
  terms subject to the conditions above. Binary releases require more compliance work.
- Defer the grant. Public visibility alone gives players and packagers no general redistribution
  permission. Hold releases until rights are clear.

## Consequences

The owner should define whether art, sounds, documentation and data have separate permissions.
A code licence cannot grant rights in third-party content. Keep a release inventory and copies
of applicable notices. Revisit this decision if the launcher starts shipping compiled mods,
an engine fork or cached game content. No binary distribution route has been tested.

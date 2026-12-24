# 0007: Distribute through Horizon's launcher and registry

- Status: Accepted
- Date: 2026-12-24
- Task: #6

## Context

Players and server operators need the same tested set of Underforge mods. We want them to
know whose code will run, what changes on update and how to recover a working world.

At [Horizon 90d62fb](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/docs/modding/src/reference/registry-index.md),
an `.hpack` is a zip with a `horizon-modpack.toml` manifest and optional overrides. Each
mod is a registry reference by ID, version and SHA-256. The launcher fetches the files and
builds native mods locally. The index supports author signatures and revocation. Horizon's
[publication guide](https://playhorizon.dev/docs/publish-a-mod) describes registry review,
including source review for native mods. The [pack installer](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/launcher/src/browser/horizon/pack.rs#L82-L105)
selects the newest usable pack for the game by ID. Reinstalling cannot select an older version.
The [manifest](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/crates/horizon-mod-package/src/modpack.rs#L24-L49)
pins the Minecraft version in `game` and has no Horizon build field. Installation, server export,
upgrade and rollback still need trials on the supported build.

## Decision

Use Horizon's launcher and registry for the first releases. Plan a separate GamesMC
launcher for later, once a stable playable pack establishes the installation and
update requirements. Publish our own `.hmod` releases to the Horizon registry first. Once all required versions
are listed, publish a manifest-only `.hpack` there and direct players to the Horizon launcher.
Use our tagged repository releases for source, checksums, release notes and the exact tested
Horizon build. Players must select that build and verify the installed pack version against
the release notes before opening a world or joining a server.

Players supply their own legal Minecraft installation and install Horizon separately.
Ship only original Underforge content with cleared rights. Exclude game files, engine
binaries, caches and third-party mods. Inspect the release archives and dependency list
before publication. The owner's licence decision blocks even the first submission. Each entry
needs an SPDX licence expression and a public HTTPS link to the corresponding source. Check
[ADR 0005](0005-licensing.md) and confirm redistribution rights for every file.

The owner must agree to the [registry policy](https://github.com/horizon-rust/horizon-mods/blob/06782b9b3c3b0d4e015b907dba4f3c0d1be8b696/MOD-POLICY.md)
before submitting, list the GitHub accounts authorised to publish updates and create and
back up a signing key outside the repository. The [registry](https://github.com/horizon-rust/horizon-mods/blob/06782b9b3c3b0d4e015b907dba4f3c0d1be8b696/README.md)
makes signing optional. Underforge requires signatures for its entries and exact-SDK build
evidence for each native mod. Confirm the matching signed SDK and launcher are available and
the registry accepts these packages before announcing a release.

### Dedicated servers

Publish the server mod list, checksums and export instructions alongside each release.
Operators prepare the verified native mod source folders and install the matching dedicated
server SDK. After reviewing the code and giving consent, they create a local
[standalone export](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/docs/modding/src/how-to/native-mods/12-standalone-server-export.md)
on the server's OS and architecture with
`horizon-launcher native-build FOLDER --server-output DIR --version TAG --trust-native-code`.
The last flag grants permission to run native code. Use it only after verifying the sources.
Use the tested Horizon tag and a new output directory. Set `engine.path` to the printed
executable path and restart. Keep the export local. A pinned path never updates itself.
Repeat the export and switch paths for every upgrade. Verify that
[mods required on both sides](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/docs/modding/src/how-to/native-mods/11-multiplayer.md)
have matching IDs and versions before admitting players.

### Trust and updates

1. Link each release to the reviewed source commit. List native components and explain their
   access before installation. [Native code](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/docs/modding/src/how-to/native-mods/09-trust.md) runs with
   the player's privileges. Review build scripts and dependencies as well as gameplay code.
   The launcher may remember consent. Reassess changes before every build. Neither a matching
   digest nor a signature establishes safety.
2. Publish a new pack version for each changed set. Validate every package and its fit
   against the named build. Test a clean install, a client joining a matching server,
   and an upgrade on a copy of an existing world. State migration risks and local build
   prerequisites in the release notes. Let operators and players opt in together.
3. Before upgrading, close the game and launcher, stop the server and copy the entire client
   pack profile, server world and settings. Keep the previous engine export and Horizon build.
   On failure, if all components remain trusted, restore copies of those backups, select the
   old client build, point `engine.path` back to the old export and verify a test connection.
   Keep the originals intact. For players without a profile backup, publish a new pack version
   referencing the previous tested mod set if still available and compatible. This cannot undo
   a world migration. If a dependency is revoked, suspend the affected release and publish a
   reviewed replacement. Keep verification enabled.

## Alternatives

- **Building the GamesMC launcher before the first release.** Could coordinate staged upgrades, backups and custom
  diagnostics. We would own installer signing, secure self-updates, catalogue verification,
  revocation handling, platform testing and incident response. It would add another program
  players must trust and still need to maintain compatibility with Horizon's native builds.
- **Manual mod downloads.** Useful for isolated development tests. Tracking versions,
  checking every digest and matching client and server sets would fall to each operator.

## Consequences

The team avoids maintaining an installer and an update service. Releases depend on registry
availability, review time and acceptance of every referenced version. Budget time for
signing, exact-SDK build proofs, compatibility checks, clean-machine tests and support for
slow or failed local compilation. Every supported server OS and architecture needs fresh
export and connection tests per update. Operators need downtime and disk space for parallel
exports and backups. A missing dependency can delay the whole pack.

After the first stable playable release, scope a GamesMC launcher using clean-install,
upgrade and recovery trials. Start planning earlier if the registry cannot serve a required
package or engine patch. Budget for signed installers and updates, verification of pack
contents, revocation, profile migration, recovery tests and ongoing platform support.
Keep the Horizon route available until those checks pass on the supported platforms.

Decide early whether GamesMC will delegate sign-in to Horizon or sign players in itself.
For the latter, allow time for the owner to register a separate Azure application and
obtain Mojang/Microsoft approval before enabling sign-in. Horizon's registration and
approval do not transfer. Never reuse its client ID. See [Microsoft sign-in in a fork](https://github.com/horizon-rust/horizon/blob/90d62fb99dca908fc09f367abb51862a47a0c525/docs/forking.md#microsoft-sign-in-in-a-fork).

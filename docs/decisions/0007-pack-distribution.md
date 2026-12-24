# 0007: Distribute through Horizon's launcher and registry

- Status: Proposed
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
including source review for native mods. These are documented capabilities. Installation,
upgrade and rollback still need trials on the supported build.

## Decision

Publish our own `.hmod` releases to the Horizon registry first. Once all required versions
are listed, publish a manifest-only `.hpack` there and direct players to the Horizon launcher.
Use our tagged repository releases for source, checksums, release notes and the exact tested
Horizon build. Record the server's required mod set alongside the client instructions.

Players supply their own legal Minecraft installation and install Horizon separately.
Ship only original Underforge content with cleared rights. Exclude game files, engine
binaries, caches and third-party mods. Inspect the release archives and dependency list
before publication. Resolve the owner's licence choice and check the obligations identified
in [ADR 0005](0005-licensing.md) before the first release.

### Trust and updates

1. Link each release to the reviewed source commit. List native components and explain their
   access before installation. [Native code](https://playhorizon.dev/docs/mod-code) runs with
   the player's privileges. Review build scripts and dependencies as well as gameplay code.
   Require author signatures for our registry entries and protect the signing key outside
   the repository. A matching digest verifies the selected bytes. It cannot establish safety.
2. Publish a new pack version for each changed set. Validate every package and its fit
   against the named build. Test a clean install, a client joining a matching server,
   and an upgrade on a copy of an existing world. State migration risks and local build
   prerequisites in the release notes. Let operators and players opt in together.
3. Before upgrading, stop the server and back up the world and settings. Retain the previous
   version list. On failure, restore that backup with the previous tested build and pack
   only if still available and trusted. Keep the original backup intact. If a dependency is
   revoked, suspend the affected release and publish a reviewed replacement. Never instruct
   users to disable verification.

## Alternatives

- **Separate GamesMC launcher.** Could coordinate staged upgrades, backups and custom
  diagnostics. We would own installer signing, secure self-updates, catalogue verification,
  revocation handling, platform testing and incident response. It would add another program
  players must trust and still need to maintain compatibility with Horizon's native builds.
- **Manual mod downloads.** Useful for isolated development tests. Tracking versions,
  checking every digest and matching client and server sets would fall to each operator.

## Consequences

The team avoids maintaining an installer and an update service. Releases depend on registry
availability, review time and acceptance of every referenced version. Budget time for
signing, compatibility checks, clean-machine tests and support for slow or failed local
compilation. A missing dependency can delay the whole pack.

Revisit this route if the registry rejects a required original package, a supported engine
patch needs a distribution mechanism Horizon lacks, or clean-install trials show that
players cannot reliably recover a working version. Record the failing scenario and compare
the cost of an upstream fix with maintaining a separate launcher before switching.

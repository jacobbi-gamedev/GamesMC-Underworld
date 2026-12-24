# API documentation

There is no Underforge API yet, so there is nothing to document or build against.

## What goes here

- The Horizon capability audit: what mods can and cannot do, with evidence and the revision examined
- ModCore's public interface, once it exists: concepts, stability and examples
- Content data formats: schemas, versions and worked examples

Reference documentation for individual Rust items belongs in doc comments, not here. Reasons for a design belong in [decision records](../decisions/README.md).

## Available now

- [Dimensions, terrain and structures in Horizon](horizon-worldgen.md): what each kind of mod can do, from source; not yet run in the game

## What comes first

These backlog tasks produce the first content:

- "Map the native mod API to Underforge's needs" creates `docs/api/horizon-capabilities.md`.
- "Measure the cost of ticking many block entities" gives the limits for machines and networks.

Find them in [GitHub Issues](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues). Until they are done, the [capability tables](../../ARCHITECTURE.md#horizon-capabilities) list the current facts, leads and unknowns.

Horizon's own documentation: [mod code](https://playhorizon.dev/docs/mod-code), [manifest](https://playhorizon.dev/docs/mod-manifest), [API stability](https://playhorizon.dev/docs/api/stability).

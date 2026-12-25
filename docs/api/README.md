# API documentation

There is no Underforge API yet, so there is nothing to document or build against.

## What goes here

- The Horizon capability audit: what mods can and cannot do, with evidence and the revision examined
- ModCore's public interface, once it exists: concepts, stability and examples
- Content data formats: schemas, versions and worked examples

Reference documentation for individual Rust items belongs in doc comments, not here. Reasons for a design belong in [decision records](../decisions/README.md).

## Available now

- [Content data format](content-format.md): blocks, items, machines, recipes, sources and tools as data, with examples and validation rules; no loader yet
- [Dimensions, terrain and structures in Horizon](horizon-worldgen.md): what each kind of mod can do, from source, with a trial of our underground world in the game

## What comes first

- [Native mod capabilities](horizon-capabilities.md) records the source evidence, tests and remaining gaps.
- [Cost of ticking block entities](block-entity-cost.md) gives measured limits for machines and networks.

Track follow-up work in [GitHub Issues](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues).

Horizon's own documentation: [mod code](https://playhorizon.dev/docs/mod-code), [manifest](https://playhorizon.dev/docs/mod-manifest), [API stability](https://playhorizon.dev/docs/api/stability).

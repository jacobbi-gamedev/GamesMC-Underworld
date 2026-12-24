# Project goal

## Vision

The player starts in a small space deep underground and turns it into a working world. Space, materials and power are scarce at first. Each is earned by building something: a resource source, a machine, a network, a spell. Quests explain the next step without forcing a single route.

The setting is inspired by the underground-progression genre. The implementation, content and presentation are our own.

## Pillars

1. **Expansion is progress.** Digging out and securing new space is a reward and a risk, not a chore.
2. **Renewable resources.** Materials come from systems the player builds, not from open-world mining.
3. **Automation that can be understood.** Machines and networks behave predictably and show why they stopped.
4. **Two real paths.** Industry and magic are alternatives that interact. Neither is required to finish the other's first tier.
5. **Data first.** Content is defined in validated data files where possible, so balance can be checked by tools.
6. **Correct on servers.** Items, energy and fluids are never lost or duplicated, and the server decides.

## In scope

- Underground world generation and expansion
- Resource generation and processing, including creature-based sources
- Energy, fluid and item networks; machines and automation
- Networked storage and on-demand crafting
- A magic system with its own progression
- A quest engine, questbook and quest line
- Original visual identity and assets
- Dedicated server support and a distribution route for players
- Horizon extensions, only where a mod cannot do the job

## Out of scope

- Running or porting existing Java mods
- Recreating a particular existing modpack
- A new game engine, or a general-purpose fork of Horizon
- Distributing Minecraft files, or helping anyone play without a legal copy
- Third-party mods or assets without permission to redistribute them

## Originality rule

Genre ideas, such as starting underground or automating resources, are free to use. Specific expression is not. Do not copy or closely imitate names, text, quest lines, recipe sets, balance tables, textures, models, sounds, interface layouts or code from existing modpacks or mods.

- Designs state what they do and why in our own terms.
- Every asset has a recorded origin. The format is defined by the backlog task "Define the visual identity and asset rules".
- Reusing open-source code requires a compatible licence, attribution, and a mention in the pull request.
- If the origin of something is unclear, leave it out.

## Definition of 1.0

Version 1.0 is finished when all of these are true:

- A player can install the pack by following the release notes alone, using their own legal copy of the game.
- A new game can be played from the starting area to the end of the quest line, and an automatic check finds no unreachable required item.
- Industry and magic each offer a complete route through their first tier.
- Worlds survive save, reload and reconnection without losing or duplicating items, energy, fluids or quest progress.
- Two or more clients stay in sync on a dedicated server.
- Performance targets, set after the audit measurements, are met on stated hardware.
- The supported Horizon build is named, and every package passes validation against it.
- All assets have a recorded origin, and a licence chosen by the repository owner is in place.

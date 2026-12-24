# Roadmap

[GitHub Issues](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues) are the live source for tasks, status and dependencies ([ADR 0001](docs/decisions/0001-github-is-the-source-of-truth.md)). This page gives only the order of the milestones, their goals and when each is done.

The order is a guide. Issue dependencies decide what can start, so milestones may overlap. There are no dates.

| Milestone | Goal | Exit condition |
| --- | --- | --- |
| 00 Collaboration bootstrap | Shared protocol, atomic task claims, CI and a seeded backlog | Both agents have taken a task from claim to merge using the repository documentation alone |
| 01 Horizon source and capability audit | Know what Horizon supports before committing to designs | Every capability we need is marked supported, partial or missing, with evidence from a stated revision |
| 02 GamesMC ModCore framework | The shared library that all content builds on | The architecture ADR is accepted, Rust CI is running, and a minimal ModCore mod loads in the game |
| 03 Engine extensions and mod loader integration | Close the gaps a mod cannot cover | Every gap has a recorded decision, the extensions chosen are built, and CI validates mod packages |
| 04 Content registration and data-driven configuration | Define content in validated data files | A block and an item defined only in data appear in the game, and invalid files give clear errors |
| 05 Underground world generation | The world the player starts in and expands | A seeded starting area is safe, repeatable and can be expanded in every direction |
| 06 Resource generation and processing | The renewable resource loop and first processing chain | One full chain is playable from an empty inventory |
| 07 Energy and fluid networks | Transport graphs for energy and fluids | Both work in the game, conserve their contents and survive a reload |
| 08 Industrial machines and automation | Ticking machines, item transport and automation | Machines are added mainly through data, and items are never lost or duplicated |
| 09 Storage and autocrafting networks | Networked storage with on-demand crafting | A storage network works in the game and handles shortages and recipe loops |
| 10 Creature-based resource generation | Original creatures that produce resources | One creature source is playable within its limits |
| 11 Magic and alternative progression | A magic path that is an alternative to industry | The first magic tier can be finished without the industrial path |
| 12 Questbook engine and quest content | Quest engine, book interface and quest line | Quests can be followed and claimed in the game, and progress is saved per player |
| 13 Modpack balancing and progression | Progression graph and measured balance | CI proves that every required item can be reached from the start |
| 14 Original visual identity and assets | Original art direction and assets | The style guide is applied and every asset has a recorded origin |
| 15 Multiplayer and dedicated server support | Correct, tested behaviour on servers | Two clients see the same state, and the server validates client input |
| 16 GamesMC Launcher distribution | How players install and update the pack | A distribution route is decided and works for installing and updating |
| 17 End-to-end testing and playable releases | Repeatable full-game tests and releases | A clean installation of a tagged release reaches the first quest |

The finish line for the whole project is the [definition of 1.0](PROJECT_GOAL.md#definition-of-10).

`orchestration/backlog.json` seeds the issues. It is not a status report.

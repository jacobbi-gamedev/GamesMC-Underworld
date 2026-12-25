# GamesMC Underforge

An original underground technology and magic modpack for [Horizon](https://playhorizon.dev/), written in Rust. It is planned as a set of native Horizon mods, plus engine extensions where a mod is not enough: resource generation, industrial automation, storage networks, magic and quests.

## Status

**There is nothing to install or play yet.** The [storage index and planner](storage/README.md) run independently of Horizon. Game integration depends on the capability audit.

Horizon is an unofficial Rust reimplementation of Minecraft: Java Edition. It needs your own legal copy of the game, and its native mod support is experimental. Game files must never be committed here.

## Where to look

| Topic | Place |
| --- | --- |
| What we are building, and what we are not | [PROJECT_GOAL.md](PROJECT_GOAL.md) |
| Current state, proposed design, risks | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Milestones | [ROADMAP.md](ROADMAP.md) |
| First two hours underground | [The sounding room](docs/design/underground-start.md) |
| Resources, recipes and rates | [Resource loop](docs/design/resources.md) |
| First power line | [Power design](docs/design/power.md) |
| Machines | [Machine design](docs/design/machines.md), [second machines](docs/design/second-machines.md) (planned) |
| Creature care and production limits | [Creature design](docs/design/creatures.md) |
| Storage index, job planning and recovery | [Storage design](docs/design/storage.md) |
| Magic progression and abilities | [Magic design](docs/design/magic.md) |
| Live tasks | [GitHub Issues](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues) |
| How to contribute | [CONTRIBUTING.md](CONTRIBUTING.md) |
| How tasks are claimed, reviewed and merged | [Protocol](docs/orchestration/PROTOCOL.md), [recovery](docs/orchestration/RECOVERY.md), [automation](docs/orchestration/AUTOMATION.md) |
| Instructions for coding agents | [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md) |
| Decisions and their reasons | [docs/decisions](docs/decisions/README.md) |
| Visual identity and asset rules | [docs/design](docs/design/visual-identity.md) |
| Running a server | [Dedicated server](docs/dedicated-server.md) |
| What the server checks | [Client input](docs/design/client-input.md) |
| Development setup | [docs/development](docs/development/README.md) |
| API documentation | [docs/api](docs/api/README.md) |

## Licence

No licence has been chosen yet. Until the repository owner decides, all rights are reserved by default: the code is public to read, but no permission to reuse it is granted beyond what GitHub's terms allow. The backlog task "Record licensing constraints for code, mods and distribution" prepares that decision.

GamesMC Underforge is an independent project, not affiliated with Mojang, Microsoft or the Horizon project.

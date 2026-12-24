# GamesMC Underforge

An original underground technology and magic modpack for [Horizon](https://playhorizon.dev/), written in Rust. It is planned as a set of native Horizon mods, plus engine extensions where a mod is not enough: resource generation, industrial automation, storage networks, magic and quests.

## Status

**There is no game code yet, and nothing to install or play.** The repository currently holds the collaboration infrastructure (task claims, reviews, CI) and a backlog. Next comes an audit of what Horizon can support; the designs depend on its results.

Horizon is an unofficial Rust reimplementation of Minecraft: Java Edition. It needs your own legal copy of the game, and its native mod support is experimental. Game files must never be committed here.

## Where to look

| Topic | Place |
| --- | --- |
| What we are building, and what we are not | [PROJECT_GOAL.md](PROJECT_GOAL.md) |
| Current state, proposed design, risks | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Milestones | [ROADMAP.md](ROADMAP.md) |
| Storage index, job planning and recovery | [Storage design](docs/design/storage.md) |
| Live tasks | [GitHub Issues](https://github.com/jacobbi-gamedev/gamesmc-underworld/issues) |
| How to contribute | [CONTRIBUTING.md](CONTRIBUTING.md) |
| How tasks are claimed, reviewed and merged | [Protocol](docs/orchestration/PROTOCOL.md), [recovery](docs/orchestration/RECOVERY.md), [automation](docs/orchestration/AUTOMATION.md) |
| Instructions for coding agents | [AGENTS.md](AGENTS.md), [CLAUDE.md](CLAUDE.md) |
| Decisions and their reasons | [docs/decisions](docs/decisions/README.md) |
| Visual identity and asset rules | [docs/design](docs/design/visual-identity.md) |
| Development setup | [docs/development](docs/development/README.md) |
| API documentation | [docs/api](docs/api/README.md) |

## Licence

No licence has been chosen yet. Until the repository owner decides, all rights are reserved by default: the code is public to read, but no permission to reuse it is granted beyond what GitHub's terms allow. The backlog task "Record licensing constraints for code, mods and distribution" prepares that decision.

GamesMC Underforge is an independent project, not affiliated with Mojang, Microsoft or the Horizon project.

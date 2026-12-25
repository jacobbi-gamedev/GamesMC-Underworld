//! Lists everything the tables define, with the file and the references of each, so that the
//! registry can check them together. The caller turns [`Declaration`]s into registry entries.
use super::definitions::{Block, Machine, Power, Source, Tool};
use super::generated;

/// One set of tables. [`Tables::GENERATED`] is the one that ships.
#[derive(Clone, Copy, Debug)]
pub struct Tables {
    pub blocks: &'static [Block],
    pub items: &'static [&'static str],
    pub machines: &'static [Machine],
    pub sources: &'static [Source],
    pub tools: &'static [Tool],
    pub power: &'static [Power],
}

/// What a declaration defines. A block and its item share an id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Block,
    Item,
    Machine,
    Source,
    Tool,
    Power,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Declaration {
    pub kind: Kind,
    pub id: &'static str,
    /// The file that defines it, relative to `mods/underforge/`.
    pub file: String,
    /// What it needs to exist.
    pub needs: Vec<(Kind, &'static str)>,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Item => "item",
            Self::Machine => "machine",
            Self::Source => "source",
            Self::Tool => "tool",
            Self::Power => "power",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Block => "data/underforge/horizon/block",
            Self::Item => "data/underforge/horizon/item",
            Self::Machine => "definitions/machine",
            Self::Source => "definitions/source",
            Self::Tool => "definitions/tool",
            Self::Power => "definitions/power",
        }
    }

    /// The file of an id is named after it.
    fn file(self, id: &str) -> String {
        let name = id.split_once(':').map_or(id, |(_, name)| name);
        format!("{}/{name}.json", self.folder())
    }
}

impl Tables {
    pub const GENERATED: Self = Self {
        blocks: generated::BLOCKS,
        items: generated::ITEMS,
        machines: generated::MACHINES,
        sources: generated::SOURCES,
        tools: generated::TOOLS,
        power: generated::POWER,
    };

    /// Whether an item is defined, the items of blocks included.
    pub fn has_item(&self, id: &str) -> bool {
        self.items.contains(&id) || self.blocks.iter().any(|b| b.item && b.id == id)
    }

    pub fn declarations(&self) -> Vec<Declaration> {
        let own = |kind: Kind, id, needs| Declaration {
            kind,
            id,
            file: kind.file(id),
            needs,
        };
        let mut all = Vec::new();
        for block in self.blocks {
            all.push(own(Kind::Block, block.id, vec![]));
            if block.item {
                all.push(Declaration {
                    kind: Kind::Item,
                    id: block.id,
                    file: Kind::Block.file(block.id),
                    needs: vec![(Kind::Block, block.id)],
                });
            }
        }
        all.extend(self.items.iter().map(|id| own(Kind::Item, id, vec![])));
        for machine in self.machines {
            let needs = vec![(Kind::Block, machine.id)];
            all.push(own(Kind::Machine, machine.id, needs));
        }
        for source in self.sources {
            let mut needs = vec![(Kind::Block, source.mount), (Kind::Item, source.gives.id)];
            needs.extend(source.needs.iter().map(|id| (Kind::Item, *id)));
            all.push(own(Kind::Source, source.id, needs));
        }
        for tool in self.tools {
            let block = tool.bay.and_then(|bay| bay.block);
            let mut needs = vec![(Kind::Item, tool.id)];
            needs.extend(block.map(|id| (Kind::Block, id)));
            all.push(own(Kind::Tool, tool.id, needs));
        }
        for power in self.power {
            all.push(own(Kind::Power, power.id, vec![(Kind::Block, power.id)]));
        }
        all
    }
}

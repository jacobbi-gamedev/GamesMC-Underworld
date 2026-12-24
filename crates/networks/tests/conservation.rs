//! Random changes against a naive model that keeps sets and floods them again after every cut.
use std::collections::{BTreeMap, BTreeSet};
use underforge_networks::{Content, Kind, NetError, NetId, Networks, NodeId, Port, PortId, Use};

/// SplitMix64, so a failing seed can be repeated anywhere.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
}

type Line = Option<(Kind, u64)>;

#[derive(Default)]
struct Model {
    capacity: BTreeMap<u64, u64>,
    links: BTreeSet<(u64, u64)>,
    lines: Vec<(BTreeSet<u64>, Line)>,
}

impl Model {
    fn line_of(&self, node: u64) -> usize {
        let at = self.lines.iter().position(|(set, _)| set.contains(&node));
        at.unwrap()
    }

    fn neighbours(&self, node: u64) -> impl Iterator<Item = u64> + '_ {
        self.links.iter().filter_map(move |&(a, b)| {
            if a == node {
                Some(b)
            } else {
                (b == node).then_some(a)
            }
        })
    }

    fn flood(&self, start: u64) -> BTreeSet<u64> {
        let mut seen = BTreeSet::from([start]);
        let mut todo = vec![start];
        while let Some(node) = todo.pop() {
            todo.extend(self.neighbours(node).filter(|&n| seen.insert(n)));
        }
        seen
    }

    fn connect(&mut self, a: u64, b: u64) -> bool {
        let (x, y) = (self.line_of(a), self.line_of(b));
        if x != y {
            let line = match (self.lines[x].1, self.lines[y].1) {
                (Some((k, _)), Some((l, _))) if k != l => return false,
                (Some((k, n)), Some((_, m))) => Some((k, n + m)),
                (one, other) => one.or(other),
            };
            let (first, last) = (x.min(y), x.max(y));
            let (nodes, _) = self.lines.remove(last);
            self.lines[first].0.extend(nodes);
            self.lines[first].1 = line;
        }
        self.links.insert((a.min(b), a.max(b)));
        true
    }

    /// Divide one line between removed nodes and the pieces next to `border`, as documented.
    fn divide(&mut self, line: usize, removed: &[u64], border: &BTreeSet<u64>) -> Vec<(u64, Line)> {
        let (all, content) = self.lines.remove(line);
        let mut pieces: Vec<BTreeSet<u64>> = removed.iter().map(|&n| [n].into()).collect();
        for &node in border {
            if !pieces.iter().any(|p| p.contains(&node)) {
                pieces.push(self.flood(node));
            }
        }
        assert_eq!(pieces.iter().map(BTreeSet::len).sum::<usize>(), all.len());
        let weight = |set: &BTreeSet<u64>| set.iter().map(|n| self.capacity[n]).sum::<u64>();
        let total = weight(&all);
        let (mut seen, mut given) = (0, 0);
        let mut held = Vec::new();
        for (at, piece) in pieces.into_iter().enumerate() {
            seen += weight(&piece);
            let part = content.and_then(|(kind, amount)| {
                let due = amount * seen / total;
                let part = due - given;
                given = due;
                (part > 0).then_some((kind, part))
            });
            if at < removed.len() {
                held.push((removed[at], part));
            } else {
                self.lines.push((piece, part));
            }
        }
        held
    }

    fn remove(&mut self, nodes: &BTreeSet<u64>) -> Vec<(u64, Line)> {
        let mut by_line = BTreeMap::<BTreeSet<u64>, Vec<u64>>::new();
        for &node in nodes {
            let set = self.lines[self.line_of(node)].0.clone();
            by_line.entry(set).or_default().push(node);
        }
        let border: BTreeSet<u64> = nodes
            .iter()
            .flat_map(|&n| self.neighbours(n))
            .filter(|n| !nodes.contains(n))
            .collect();
        self.links
            .retain(|(a, b)| !nodes.contains(a) && !nodes.contains(b));
        let mut held = Vec::new();
        for (set, removed) in by_line {
            let line = self.line_of(removed[0]);
            let near = border.intersection(&set).copied().collect();
            held.extend(self.divide(line, &removed, &near));
        }
        for node in nodes {
            self.capacity.remove(node);
        }
        held.sort_unstable();
        held
    }

    fn check(&self, networks: &Networks) {
        assert_eq!(networks.iter().count(), self.lines.len());
        for (nodes, line) in &self.lines {
            let net = net(networks, *nodes.first().unwrap());
            let summary = networks.summary(net).unwrap();
            assert_eq!(plain(summary.content), *line);
            assert_eq!(summary.nodes, nodes.len());
            let capacity: u64 = nodes.iter().map(|n| self.capacity[n]).sum();
            assert_eq!(summary.capacity, capacity);
            let shares = networks.shares(net).unwrap();
            assert!(shares.iter().map(|(n, _)| n.0).eq(nodes.iter().copied()));
            let mut total = 0;
            for (node, share) in shares {
                assert_eq!(networks.network_of(node), Some(net));
                if let Some(share) = share {
                    assert_eq!(Some(share.kind), line.map(|l| l.0));
                    assert!(share.amount > 0 && share.amount <= self.capacity[&node.0]);
                    total += share.amount;
                }
            }
            assert_eq!(total, line.map_or(0, |l| l.1));
        }
    }

    fn totals(&self) -> BTreeMap<Kind, u64> {
        let mut totals = BTreeMap::new();
        for (kind, amount) in self.lines.iter().filter_map(|l| l.1) {
            *totals.entry(kind).or_default() += amount;
        }
        totals
    }
}

fn net(networks: &Networks, node: u64) -> NetId {
    networks.network_of(NodeId(node)).unwrap()
}

fn plain(content: Option<Content>) -> Line {
    content.map(|c| (c.kind, c.amount))
}

fn content(line: Line) -> Option<Content> {
    line.map(|(kind, amount)| Content { kind, amount })
}

fn plain_held(held: Vec<(NodeId, Option<Content>)>) -> Vec<(u64, Line)> {
    held.into_iter().map(|(n, c)| (n.0, plain(c))).collect()
}

fn random_ports(random: &mut Random, nodes: &BTreeSet<u64>, usual: Kind) -> Vec<Port> {
    let mut ports = Vec::new();
    for &node in nodes {
        for side in 0..random.below(3) as u8 {
            let kind = if random.below(20) == 0 {
                3 - usual
            } else {
                usual
            };
            let amount = random.below(30);
            let some = (random.below(3) > 0).then_some(kind);
            let usage = match random.below(3) {
                0 => Use::Provider(Content { kind, amount }),
                1 => Use::Consumer {
                    kind: some,
                    room: amount,
                },
                _ => Use::Buffer {
                    kind: some,
                    offer: if some.is_some() { random.below(20) } else { 0 },
                    room: amount,
                },
            };
            let id = PortId {
                node: NodeId(node),
                side,
            };
            ports.push(Port { id, usage });
        }
    }
    random.shuffle(&mut ports);
    ports
}

/// Check one plan against its ports and return how much the line gains or loses.
fn check_plan(networks: &Networks, net: NetId, ports: &[Port]) -> Result<(Kind, i64), NetError> {
    let line = networks.summary(net).unwrap();
    let plan = networks.plan(net, ports)?;
    let (mut limits, mut unmet, mut unused) = (BTreeMap::new(), 0, 0);
    for port in ports {
        let (kind, offer, room) = match port.usage {
            Use::Provider(c) => (Some(c.kind), c.amount, 0),
            Use::Consumer { kind, room } => (kind, 0, room),
            Use::Buffer { kind, offer, room } => (kind, offer, room),
        };
        let fits = kind.is_none() || kind == plan.kind();
        assert_eq!(plan.blocked().contains(&port.id), !fits && offer > 0);
        limits.insert(port.id, if fits { (offer, room) } else { (0, 0) });
        if fits {
            unused += offer;
            if matches!(port.usage, Use::Consumer { .. }) {
                unmet += room;
            }
        }
    }
    let (mut given, mut taken) = (0, 0);
    for (id, amount) in plan.gives() {
        assert!(*amount > 0 && *amount <= limits[id].0);
        given += amount;
        unused -= amount;
    }
    for (id, amount) in plan.takes() {
        assert!(*amount > 0 && *amount <= limits[id].1);
        assert!(!plan.gives().iter().any(|(other, _)| other == id));
        taken += amount;
        if ports
            .iter()
            .any(|p| p.id == *id && matches!(p.usage, Use::Consumer { .. }))
        {
            unmet -= amount;
        }
    }
    let gain = given as i64 - taken as i64;
    // A consumer goes short only when every source is used up.
    if unmet > 0 {
        assert_eq!(unused, 0);
        assert_eq!(line.content.map_or(0, |c| c.amount) as i64 + gain, 0);
    }
    Ok((plan.kind().unwrap_or(0), gain))
}

#[test]
fn nothing_is_created_or_lost_in_random_changes() {
    let (mut cuts, mut refused, mut flows, mut conflicts) = (0, 0, 0, 0);
    for seed in 0..300 {
        let mut random = Random(seed);
        let mut networks = Networks::default();
        let mut model = Model::default();
        // What was put in, minus what was taken out.
        let mut ledger = BTreeMap::<Kind, u64>::new();
        // Unloaded nodes wait here with their capacity and share.
        let mut unloaded = BTreeMap::<u64, (u64, Line)>::new();
        for _ in 0..250 {
            let (a, b) = (random.below(36), random.below(36));
            let near = if random.below(2) == 0 { a + 1 } else { a + 6 };
            let b = if random.below(10) == 0 { b } else { near };
            match random.below(12) {
                0..=2 => {
                    let kind = 1 + u32::from(random.below(8) == 0);
                    let capacity = random.below(50);
                    let line = Some((kind, random.below(capacity + 1))).filter(|l| l.1 > 0);
                    let fresh = !unloaded.contains_key(&a);
                    let (capacity, line) = unloaded.remove(&a).unwrap_or((capacity, line));
                    let added = networks.insert(NodeId(a), capacity, content(line));
                    if model.capacity.contains_key(&a) {
                        assert_eq!(added, Err(NetError::NodeExists(NodeId(a))));
                        continue;
                    }
                    added.unwrap();
                    model.capacity.insert(a, capacity);
                    model.lines.push(([a].into(), line));
                    if let Some((kind, amount)) = line.filter(|_| fresh) {
                        *ledger.entry(kind).or_default() += amount;
                    }
                }
                3..=7 => {
                    let result = networks.connect(NodeId(a), NodeId(b));
                    let known = |n| model.capacity.contains_key(&n);
                    if !known(a) || !known(b) {
                        assert!(matches!(result, Err(NetError::UnknownNode(_))));
                    } else if a == b {
                        assert_eq!(result, Err(NetError::SelfLink(NodeId(a))));
                    } else if model.connect(a, b) {
                        result.unwrap();
                    } else {
                        assert!(matches!(result, Err(NetError::KindConflict(..))));
                        refused += 1;
                    }
                }
                8 => {
                    // Mostly a real link, sometimes a guess.
                    let at = random.below(model.links.len() as u64 + 1) as usize;
                    let (a, b) = model.links.iter().nth(at).copied().unwrap_or((a, b));
                    let link = (a.min(b), a.max(b));
                    let result = networks.disconnect(NodeId(a), NodeId(b));
                    if model.links.remove(&link) {
                        assert_eq!(result, Ok(true));
                        let before = model.lines.len();
                        let line = model.line_of(a);
                        model.divide(line, &[], &[a, b].into());
                        cuts += usize::from(model.lines.len() > before);
                    } else {
                        assert_ne!(result, Ok(true));
                    }
                }
                9 => {
                    // A broken node loses its share, an unloaded group keeps it.
                    let unload = random.below(2) == 0;
                    let wanted: BTreeSet<u64> = if unload {
                        (a..a + 1 + random.below(9)).collect()
                    } else {
                        [a].into()
                    };
                    let present: BTreeSet<u64> = wanted
                        .into_iter()
                        .filter(|n| model.capacity.contains_key(n))
                        .collect();
                    let mut ids: Vec<NodeId> = present.iter().map(|&n| NodeId(n)).collect();
                    random.shuffle(&mut ids);
                    let capacity = model.capacity.clone();
                    let held = plain_held(networks.remove(&ids).unwrap());
                    let before = model.lines.len();
                    assert_eq!(held, model.remove(&present));
                    cuts += usize::from(model.lines.len() > before);
                    for (node, line) in held {
                        if unload {
                            unloaded.insert(node, (capacity[&node], line));
                        } else if let Some((kind, amount)) = line {
                            *ledger.get_mut(&kind).unwrap() -= amount;
                        }
                    }
                }
                _ => {
                    if model.lines.is_empty() {
                        continue;
                    }
                    let at = random.below(model.lines.len() as u64) as usize;
                    let (nodes, line) = model.lines[at].clone();
                    let net = net(&networks, *nodes.first().unwrap());
                    let ports = random_ports(&mut random, &nodes, line.map_or(1, |l| l.0));
                    let Ok((kind, gain)) = check_plan(&networks, net, &ports) else {
                        assert!(line.is_none());
                        conflicts += 1;
                        continue;
                    };
                    let plan = networks.plan(net, &ports).unwrap();
                    flows += usize::from(gain != 0);
                    networks.commit(plan).unwrap();
                    let amount = line.map_or(0, |l| l.1).checked_add_signed(gain).unwrap();
                    model.lines[at].1 = (amount > 0).then_some((kind, amount));
                    if gain != 0 {
                        let total = ledger.entry(kind).or_default();
                        *total = total.checked_add_signed(gain).unwrap();
                    }
                }
            }
            model.check(&networks);
            let mut present = model.totals();
            for (kind, amount) in unloaded.values().filter_map(|(_, line)| *line) {
                *present.entry(kind).or_default() += amount;
            }
            ledger.retain(|_, amount| *amount > 0);
            assert_eq!(present, ledger, "seed {seed}");
        }
    }
    // The run is only worth something if it reached the interesting cases.
    println!("{cuts} cuts, {refused} refused joins, {flows} flows, {conflicts} mixed offers");
    assert!(cuts > 500 && refused > 500 && flows > 500 && conflicts > 10);
}

#[test]
fn results_do_not_depend_on_the_order_of_building_or_listing() {
    for seed in 0..100 {
        let mut random = Random(seed);
        let nodes: Vec<(u64, u64)> = (0..36).map(|n| (n, random.below(40))).collect();
        let mut links = Vec::new();
        for n in 0..36 {
            for other in [n + 1, n + 6] {
                if other < 36 && random.below(3) > 0 {
                    links.push((n, other));
                }
            }
        }
        let ports: Vec<Port> = random_ports(&mut random, &(0..36).collect(), 1)
            .into_iter()
            .filter(|p| p.offered_kind() != Some(2))
            .collect();
        let mut expected = None;
        for _ in 0..4 {
            let (mut nodes, mut links, mut ports) = (nodes.clone(), links.clone(), ports.clone());
            random.shuffle(&mut nodes);
            random.shuffle(&mut links);
            random.shuffle(&mut ports);
            let mut networks = Networks::default();
            for (n, capacity) in nodes {
                let line = Some((1, capacity / 2)).filter(|l| l.1 > 0);
                networks.insert(NodeId(n), capacity, content(line)).unwrap();
            }
            for (a, b) in links {
                networks.connect(NodeId(a), NodeId(b)).unwrap();
            }
            let mut log = Vec::new();
            for step in 0..6 {
                let starts: BTreeSet<NodeId> = networks
                    .iter()
                    .map(|net| networks.shares(net).unwrap()[0].0)
                    .collect();
                for start in starts {
                    let net = networks.network_of(start).unwrap();
                    let mine: Vec<Port> = ports
                        .iter()
                        .filter(|p| networks.network_of(p.id.node) == Some(net))
                        .copied()
                        .collect();
                    let plan = networks.plan(net, &mine).unwrap();
                    log.push(format!("{:?} {:?}", plan.gives(), plan.takes()));
                    networks.commit(plan).unwrap();
                    log.push(format!("{:?}", networks.shares(net).unwrap()));
                }
                let mut gone = vec![NodeId(step * 5), NodeId(step * 5 + 3)];
                random.shuffle(&mut gone);
                gone.retain(|&n| networks.network_of(n).is_some());
                log.push(format!("{:?}", networks.remove(&gone).unwrap()));
                ports.retain(|p| !gone.contains(&p.id.node));
            }
            assert_eq!(
                *expected.get_or_insert_with(|| log.clone()),
                log,
                "seed {seed}"
            );
        }
    }
}

trait OfferedKind {
    fn offered_kind(&self) -> Option<Kind>;
}

impl OfferedKind for Port {
    fn offered_kind(&self) -> Option<Kind> {
        match self.usage {
            Use::Provider(c) => Some(c.kind),
            Use::Consumer { kind, .. } | Use::Buffer { kind, .. } => kind,
        }
    }
}

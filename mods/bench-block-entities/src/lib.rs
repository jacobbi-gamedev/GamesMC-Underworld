//! uf_bench: measures the server tick with many ticking block entities. Development only.
//!
//! It runs by itself in any world: it force-loads 16 chunks, adds block entities in steps and
//! prints one `uf_bench` line per step on standard error, then `uf_bench: done`.

use mod_api::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const COUNTER: &str = "uf_bench:counter";
const OVERWORLD: &str = "minecraft:overworld";
/// Blocks along one side of the force-loaded square.
const SIDE: i32 = 64;
const BASE_Y: i32 = 200;
/// Ticks before the first step, so that joining and chunk loading are over.
const SETTLE: u32 = 100;
/// Ticks ignored after each change, then ticks measured.
const WARM_UP: u32 = 40;
const MEASURE: usize = 160;

/// Total block entities, and whether each one saves a new value every tick. Counts never shrink.
const STEPS: [(i32, bool); 7] = [
    (0, false),
    (100, false),
    (100, true),
    (1_000, false),
    (1_000, true),
    (10_000, false),
    (10_000, true),
];

static SAVES: AtomicBool = AtomicBool::new(false);
static TICKS: AtomicU64 = AtomicU64::new(0);

struct Counter;

#[mod_api::horizon_part]
impl BlockPart for Counter {}

#[mod_api::horizon_part]
impl BlockEntityPart for Counter {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == COUNTER {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, _: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        TICKS.fetch_add(1, Relaxed);
        if SAVES.load(Relaxed) {
            let next = match event.entity.nbt.get(&"count".into()) {
                Some(Tag::Long(n)) => n + 1,
                _ => 1,
            };
            event.entity.nbt.insert("count".into(), Tag::Long(next));
        } else {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

#[derive(Default)]
struct Run {
    settled: u32,
    step: usize,
    waited: u32,
    placed: i32,
    started: Option<Instant>,
    ticks_before: u64,
    times: Vec<f64>,
}

#[derive(Default)]
struct Bench(Mutex<Run>);

impl Run {
    fn start(&mut self, host: &mut dyn ServerHost) -> Result<(), String> {
        if self.settled < SETTLE {
            if self.settled == 0 {
                let end = SIDE - 1;
                host.commands()
                    .run_command(&format!("forceload add 0 0 {end} {end}"));
            }
            self.settled += 1;
            return Ok(());
        }
        let Some(&(total, saves)) = STEPS.get(self.step) else {
            return Ok(());
        };
        if self.waited == 0 {
            SAVES.store(saves, Relaxed);
            place(host, self.placed, total)?;
            self.placed = total;
        }
        self.waited += 1;
        if self.waited > WARM_UP {
            if self.times.is_empty() {
                self.ticks_before = TICKS.load(Relaxed);
            }
            self.started = Some(Instant::now());
        }
        Ok(())
    }

    fn end(&mut self) {
        let Some(started) = self.started.take() else {
            return;
        };
        self.times.push(started.elapsed().as_secs_f64() * 1000.0);
        if self.times.len() < MEASURE {
            return;
        }
        let (total, saves) = STEPS[self.step];
        // Proves that every placed block entity really ticked.
        let per_tick = (TICKS.load(Relaxed) - self.ticks_before) as f64 / MEASURE as f64;
        self.times.sort_by(f64::total_cmp);
        let mean = self.times.iter().sum::<f64>() / MEASURE as f64;
        eprintln!(
            "uf_bench: entities={total} saves={saves} ticked={per_tick:.1} mean_ms={mean:.3} \
             median_ms={:.3} p95_ms={:.3} max_ms={:.3}",
            self.times[MEASURE / 2],
            self.times[MEASURE * 95 / 100],
            self.times[MEASURE - 1],
        );
        self.times.clear();
        self.waited = 0;
        self.step += 1;
        if self.step == STEPS.len() {
            eprintln!("uf_bench: done");
        }
    }
}

/// Fills the square layer by layer, so 10,000 blocks are spread over 16 chunks.
fn place(host: &mut dyn ServerHost, from: i32, to: i32) -> Result<(), String> {
    let level = host.level(OVERWORLD).ok_or("no Overworld")?;
    let block = host.block_state_id(COUNTER).ok_or("no counter block")?;
    for i in from..to {
        let pos = [i % SIDE, BASE_Y + i / (SIDE * SIDE), i / SIDE % SIDE];
        level
            .set_block(host, pos, block, BlockUpdateFlags::CLIENTS)
            .map_err(|error| format!("{pos:?}: {error:?}"))?;
    }
    Ok(())
}

#[mod_api::horizon_mod]
impl Hooks for Bench {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let kind = r.block_entity_type("counter").blocks(&[COUNTER]).build();
        r.block_entity_part(&kind, Counter)
            .expect("the counter's part attaches once");
    }

    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        event
            .blocks
            .push(Block::new(COUNTER, "minecraft:stone").with_item(true));
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        let mut run = self.0.lock().expect("no hook panics while measuring");
        match event.phase {
            ServerTickPhase::ServerTickStart { .. } => {
                if let Err(error) = run.start(host) {
                    eprintln!("uf_bench: stopped: {error}");
                    run.step = STEPS.len();
                }
            }
            ServerTickPhase::ServerTickEnd { .. } => run.end(),
            _ => {}
        }
    }
}

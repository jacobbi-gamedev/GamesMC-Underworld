//! Yields of the shipped sources, and the rules of time, sites and strokes.
use underforge_content::{
    definitions::*,
    generated::{RULES, SOURCES},
    yields::*,
};

fn shipped(id: &str) -> (Source, Rules) {
    let found = SOURCES.iter().find(|source| source.id == id);
    (*found.unwrap(), RULES.unwrap())
}

fn holds(source: &Source) -> u32 {
    match source.work {
        Work::Timed { holds, .. } => holds.into(),
        Work::Stroke => panic!("not timed"),
    }
}

fn timed() -> Vec<Source> {
    let timed = |s: &&Source| matches!(s.work, Work::Timed { .. });
    SOURCES.iter().filter(timed).copied().collect()
}

#[test]
fn a_timed_source_gives_one_product_each_period_until_it_is_full() {
    let rules = RULES.unwrap();
    assert!(!timed().is_empty());
    for source in timed() {
        let period = u64::from(source.period);
        let each = u32::from(source.gives.count);
        let fresh = Store::new(1000);
        let at = |now| fresh.settle(&source, &rules, now).unwrap();
        assert_eq!(at(1000 + period - 1).amount, 0);
        assert_eq!(at(1000 + period - 1).wait(&source, &rules), Some(1));
        assert_eq!(at(1000 + period).amount, each);
        let fill = u64::from(holds(&source) / each) * period;
        assert_eq!(at(1000 + fill - 1).amount, holds(&source) - each);
        assert_eq!(at(1000 + fill).amount, holds(&source));
        assert_eq!(at(u64::MAX / 2).amount, holds(&source));
    }
}

#[test]
fn looking_often_gains_and_loses_nothing() {
    let (source, rules) = shipped("underforge:rough_screen");
    let end = 5 * u64::from(source.period) + 17;
    let mut often = Store::new(0);
    for now in (0..=end).step_by(7).chain([end]) {
        often = often.settle(&source, &rules, now).unwrap();
    }
    assert_eq!(Some(often), Store::new(0).settle(&source, &rules, end));
    assert_eq!((often.amount, often.elapsed), (5, 17));
}

#[test]
fn a_full_source_starts_again_only_after_it_is_emptied() {
    let (source, rules) = shipped("underforge:rough_screen");
    let period = u64::from(source.period);
    let mut full = Store::new(0).settle(&source, &rules, 100 * period).unwrap();
    assert_eq!((full.amount, full.elapsed), (holds(&source), 0));
    full.amount -= 1;
    let later = |ticks| full.settle(&source, &rules, 100 * period + ticks).unwrap();
    assert_eq!(later(period - 1).amount, holds(&source) - 1);
    assert_eq!(later(period).amount, holds(&source));
}

#[test]
fn a_clock_that_goes_back_gains_and_loses_nothing() {
    let (source, rules) = shipped("underforge:screen");
    let store = Store {
        amount: 3,
        since: 5000,
        elapsed: 12,
        mounts: 1,
        loud_until: 5100,
    };
    let back = store.settle(&source, &rules, 1000).unwrap();
    assert_eq!((back.amount, back.elapsed, back.since), (3, 12, 1000));
    // The hum has as long to go as before.
    assert_eq!(back.loud_until, 1100);
}

#[test]
fn a_crowded_site_shares_what_two_would_make() {
    let (source, rules) = shipped("underforge:screen");
    let period = u64::from(source.period);
    let made = |mounts, now| {
        let store = Store {
            mounts,
            ..Store::new(0)
        };
        store.settle(&source, &rules, now).unwrap().amount
    };
    assert_eq!(made(1, 4 * period), 4);
    assert_eq!(made(2, 4 * period), 4);
    assert_eq!(made(4, 4 * period), 2);
    // A new neighbour changes the speed from then on, and keeps the share of the work done.
    let half = Store {
        mounts: 2,
        ..Store::new(0)
    }
    .resite(&source, &rules, period / 2, 4, 0)
    .unwrap();
    assert_eq!((half.amount, half.elapsed, half.mounts), (0, period, 4));
    assert_eq!(half.wait(&source, &rules), Some(period));
}

#[test]
fn loud_rock_slows_a_bed_and_speeds_up_a_screen_until_the_hum_ends() {
    let (bed, rules) = shipped("underforge:bed");
    let (screen, _) = shipped("underforge:screen");
    let hum = u64::from(rules.hum_time);
    let loud = Store::new(0).resite(&bed, &rules, 0, 1, hum).unwrap();
    let period = u64::from(bed.period);
    // The design doubles the period: this hum is worth half its time.
    assert_eq!(loud.wait(&bed, &rules), Some(period + hum / 2));
    let at = |now| loud.settle(&bed, &rules, now).unwrap();
    assert_eq!(at(period + hum / 2 - 1).amount, 0);
    assert_eq!(at(period + hum / 2).amount, 1);
    assert!(at(hum - 1).is_loud() && !at(hum).is_loud());
    // Two strokes: the second one starts the time again and adds nothing to the first.
    let twice = loud.resite(&bed, &rules, hum / 2, 1, hum / 2 + hum);
    let twice = twice.unwrap().settle(&bed, &rules, period).unwrap();
    assert_eq!(twice.elapsed, period - hum * 3 / 4);
    let loud = Store::new(0).resite(&screen, &rules, 0, 1, hum).unwrap();
    let made = hum / u64::from(screen.period) * 2;
    let end = loud.settle(&screen, &rules, hum).unwrap();
    assert_eq!((u64::from(end.amount), end.elapsed), (made, 0));
}

#[test]
fn looking_often_changes_nothing_when_the_rock_is_loud_for_a_while() {
    for source in timed() {
        let rules = RULES.unwrap();
        let start = |mounts| {
            let store = Store::new(0).resite(&source, &rules, 0, mounts, 0);
            store.unwrap().resite(&source, &rules, 1000, mounts, 3400)
        };
        for mounts in [1, 4] {
            let start = start(mounts).unwrap();
            let mut often = start;
            for now in (1020..=12_000).step_by(20) {
                often = often.settle(&source, &rules, now).unwrap();
                assert_eq!(Some(often), start.settle(&source, &rules, now));
            }
        }
    }
}

#[test]
fn beds_do_not_share_a_site_with_screens() {
    let site = |id| match shipped(id).0.work {
        Work::Timed { site, .. } => site,
        Work::Stroke => panic!("not timed"),
    };
    assert_eq!(site("underforge:screen"), site("underforge:rough_screen"));
    assert_ne!(site("underforge:bed"), site("underforge:screen"));
}

#[test]
fn a_lowered_limit_takes_nothing_away() {
    let (source, rules) = shipped("underforge:rough_screen");
    let store = Store {
        amount: holds(&source) + 5,
        ..Store::new(0)
    };
    let settled = store.settle(&source, &rules, 1_000_000).unwrap();
    assert_eq!(settled.amount, holds(&source) + 5);
}

#[test]
fn a_site_is_a_box_around_each_mount() {
    let mounts = [[0, 0, 0], [4, -4, 4], [5, 0, 0], [100, 0, 0]];
    assert_eq!(share(&mounts, 4), [2, 3, 2, 1]);
    assert_eq!(share(&[[i32::MIN; 3], [i32::MAX; 3]], 4), [1, 1]);
}

#[test]
fn a_stroke_takes_a_whole_period_of_holding_on() {
    let (reed, _) = shipped("underforge:reed");
    assert_eq!(reed.work, Work::Stroke);
    let period = u64::from(reed.period);
    let mut stroke = Stroke::begin(100);
    let mut done = 0;
    for tick in (0..=10 * period).step_by(4) {
        done += u32::from(stroke.keep(100 + tick, reed.period) == Stroking::Done);
    }
    assert_eq!(done, 10);
    // Letting go, or clicking slower than the pause, starts again.
    let mut stroke = Stroke::begin(0);
    for click in 1..20 {
        let now = click * (Stroke::PAUSE + 1);
        assert_eq!(stroke.keep(now, reed.period), Stroking::Going(0));
    }
    // Clicking faster gains nothing.
    let mut stroke = Stroke::begin(0);
    let fast = (0..period).filter(|&now| stroke.keep(now, reed.period) == Stroking::Done);
    assert_eq!(fast.count(), 0);
}

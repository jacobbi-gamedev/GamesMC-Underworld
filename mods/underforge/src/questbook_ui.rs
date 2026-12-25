//! Client view only. A queued claim never changes the displayed balance.
use crate::quests::{Progress, QUESTS};
use mod_api::{
    ClientHost, DrawContext, Flow, KeyConflictContext, KeyRegistration, PayloadBytes, PayloadId,
    Registrar, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent,
};
use std::sync::Mutex;

const MOD: &str = "underforge";
const KEY: &str = "questbook";
static BOOK: Mutex<Option<Book>> = Mutex::new(None);

pub fn register(registrar: &mut dyn Registrar) {
    registrar.register_key_mapping(
        KeyRegistration::new(KEY, "key.keyboard.j")
            .label("Questbook")
            .context(KeyConflictContext::InGame),
    );
}

struct Snapshot {
    credits: u64,
    rows: Vec<Progress>,
}

// The negotiated catalog fixes row order. Never display server-provided strings.
fn decode(bytes: &[u8]) -> Option<Snapshot> {
    let mut lines = std::str::from_utf8(bytes).ok()?.lines();
    let credits = lines.next()?.parse().ok()?;
    let mut rows = Vec::with_capacity(QUESTS.len());
    for quest in QUESTS {
        let (count, flags) = lines.next()?.split_once(' ')?;
        let count = count.parse().ok()?;
        let (completed, claimed) = match flags {
            "0 0" if count < quest.count => (false, false),
            "1 0" => (true, false),
            "1 1" => (true, true),
            _ => return None,
        };
        rows.push(Progress {
            count,
            completed,
            claimed,
        });
    }
    lines.next().is_none().then_some(Snapshot { credits, rows })
}

pub fn receive(bytes: &[u8]) {
    if let Ok(mut state) = BOOK.lock()
        && let Some(book) = state.as_mut()
    {
        book.snapshot = decode(bytes);
        book.waiting = false;
    }
}

#[derive(Default)]
struct Book {
    selected: usize,
    link: usize,
    snapshot: Option<Snapshot>,
    waiting: bool,
    close: bool,
    layout: Option<Layout>,
}

impl Book {
    fn progress(&self, index: usize) -> Option<Progress> {
        self.snapshot.as_ref()?.rows.get(index).copied()
    }

    fn claimable(&self) -> bool {
        !self.waiting
            && self
                .progress(self.selected)
                .is_some_and(|p| p.completed && !p.claimed)
    }

    // One link at a time keeps even branching quests usable on small screens.
    fn links(&self) -> Vec<(&'static str, usize)> {
        let Some(quest) = QUESTS.get(self.selected) else {
            return vec![];
        };
        QUESTS
            .iter()
            .enumerate()
            .filter_map(|(i, other)| {
                if quest.requires.contains(&other.id) {
                    Some(("Requires", i))
                } else if other.requires.contains(&quest.id) {
                    Some(("Leads to", i))
                } else {
                    None
                }
            })
            .collect()
    }

    fn act(&mut self, action: Action) -> Option<String> {
        match action {
            Action::Close => self.close = true,
            Action::Previous | Action::Next if !QUESTS.is_empty() => {
                let step = if action == Action::Previous {
                    QUESTS.len() - 1
                } else {
                    1
                };
                self.selected = (self.selected + step) % QUESTS.len();
                self.link = 0;
            }
            Action::Cycle => self.link = (self.link + 1) % self.links().len().max(1),
            Action::Follow => {
                if let Some(&(_, index)) = self.links().get(self.link) {
                    self.selected = index;
                    self.link = 0;
                }
            }
            Action::Refresh => {
                self.waiting = true;
                return Some("view".into());
            }
            Action::Claim if self.claimable() => {
                self.waiting = true;
                return Some(format!("claim {}", QUESTS.get(self.selected)?.id));
            }
            _ => {}
        }
        None
    }
}

fn perform(host: &dyn ClientHost, action: Action) {
    let request = BOOK
        .lock()
        .ok()
        .and_then(|mut slot| slot.as_mut()?.act(action));
    if let Some(message) = request {
        let channel = PayloadId(crate::questbook_server::CHANNEL.into());
        if host.local_player().is_none()
            || host
                .queue_payload_to_server(&channel, PayloadBytes(message.into_bytes()))
                .is_err()
        {
            receive(b"error");
        }
    }
}

pub fn client_tick_pre(host: &mut dyn ClientHost) {
    if host.mod_screen() == Some(MOD) {
        let close = BOOK
            .lock()
            .is_ok_and(|slot| slot.as_ref().is_some_and(|b| b.close));
        if close || host.local_player().is_none() {
            host.mod_screen_close(MOD);
        }
        return;
    }
    // Discard the previous world/player's view, including after Escape.
    if let Ok(mut slot) = BOOK.lock() {
        *slot = None;
    }
    if host.playing()
        && host.local_player().is_some()
        && host.consume_click(MOD, KEY)
        && host.mod_screen_open(MOD)
    {
        if let Ok(mut slot) = BOOK.lock() {
            *slot = Some(Book {
                selected: QUESTS
                    .iter()
                    .position(|q| q.requires.is_empty())
                    .unwrap_or_default(),
                ..Book::default()
            });
        }
        perform(host, Action::Refresh);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Previous,
    Next,
    Cycle,
    Follow,
    Claim,
    Refresh,
    Close,
}

pub fn screen_key_pressed_pre(
    host: &dyn ClientHost,
    event: &mut ScreenKeyPressedPreEvent<'_>,
) -> Flow {
    if host.mod_screen() != Some(MOD) {
        return Flow::Continue;
    }
    let action = match event.key {
        "key.keyboard.left" => Action::Previous,
        "key.keyboard.right" => Action::Next,
        "key.keyboard.tab" => Action::Cycle,
        "key.keyboard.space" => Action::Follow,
        "key.keyboard.enter" => Action::Claim,
        "key.keyboard.r" => Action::Refresh,
        _ => return Flow::Continue, // Horizon handles Escape.
    };
    if !event.repeat {
        perform(host, action);
    }
    Flow::Cancel
}

type Rect = [f32; 4];
const BUTTONS: [(Action, &str, Rect); 7] = [
    (Action::Previous, "< Left", [10., 29., 48., 20.]),
    (Action::Next, "Right >", [238., 29., 48., 20.]),
    (Action::Cycle, "Tab: Link", [10., 120., 78., 20.]),
    (Action::Follow, "Space: Follow", [92., 120., 106., 20.]),
    (Action::Close, "Esc: Close", [202., 120., 84., 20.]),
    (Action::Claim, "Enter: Claim reward", [10., 149., 168., 22.]),
    (Action::Refresh, "R: Refresh", [182., 149., 104., 22.]),
];

#[derive(Clone, Copy)]
struct Layout {
    x: f32,
    y: f32,
    scale: f32,
}

impl Layout {
    fn new([w, h]: [f32; 2]) -> Self {
        let scale = (w / 296.).min(h / 182.).min(1.);
        Self {
            x: ((w - 296. * scale) / 2.).floor(),
            y: ((h - 182. * scale) / 2.).floor(),
            scale,
        }
    }

    fn rect(self, [x, y, w, h]: Rect) -> Rect {
        [
            self.x + x * self.scale,
            self.y + y * self.scale,
            w * self.scale,
            h * self.scale,
        ]
    }

    fn hit(self, [mx, my]: [f32; 2]) -> Option<Action> {
        BUTTONS.iter().find_map(|&(action, _, rect)| {
            let [x, y, w, h] = self.rect(rect);
            (mx >= x && mx < x + w && my >= y && my < y + h).then_some(action)
        })
    }

    fn label(self, draw: &mut dyn DrawContext, rect: Rect, text: &str, color: u32) {
        let [x, y, w, h] = self.rect(rect);
        let width = draw.text_width(text).max(1.);
        let scale = self.scale.min((w - 4. * self.scale) / width);
        let at = [x + (w - width * scale) / 2., y + (h - 8. * scale) / 2.];
        draw.text_scaled(text, at, color, false, scale);
    }
}

pub fn screen_mouse_button_pressed_pre(
    host: &dyn ClientHost,
    event: &mut ScreenMouseButtonPressedPreEvent<'_>,
) -> Flow {
    if host.mod_screen() != Some(MOD) || event.button != 0 {
        return Flow::Continue;
    }
    let action = BOOK
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref()?.layout?.hit(event.screen.mouse));
    if let Some(action) = action {
        perform(host, action);
        return Flow::Cancel;
    }
    Flow::Continue
}

fn name(id: &str) -> String {
    id.trim_start_matches("underforge:").replace('_', " ")
}

pub fn screen_render_post(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if host.mod_screen() != Some(MOD) {
        return;
    }
    let draw = &mut *event.draw;
    let [w, h] = draw.size();
    let panel = Layout::new([w, h]);
    let Ok(mut slot) = BOOK.lock() else { return };
    let Some(book) = slot.as_mut() else { return };
    book.layout = Some(panel);
    let links = book.links();
    let hover = panel.hit(event.screen.mouse);
    let white = 0xfff1_efe7;
    let gold = 0xffff_c774;
    let mint = 0xff97_e3cb;
    draw.fill([0., 0., w, h], 0x8506_0e16);
    draw.fill(panel.rect([0., 0., 296., 182.]), 0xff14_202b);
    draw.fill(panel.rect([0., 0., 296., 2.]), gold);
    let status = match &book.snapshot {
        _ if book.waiting => "Waiting for server".into(),
        None => "Unavailable - try R".into(),
        Some(s) if s.credits == 1 => "1 credit".into(),
        Some(s) => format!("{} credits", s.credits),
    };
    panel.label(
        draw,
        [10., 6., 276., 18.],
        &format!("QUESTBOOK   /   {status}"),
        gold,
    );
    if let Some(q) = QUESTS.get(book.selected) {
        let title = format!("{} / {}   {}", book.selected + 1, QUESTS.len(), name(q.id));
        panel.label(draw, [60., 29., 176., 20.], &title, white);
        let mut fraction = 0.;
        let progress = match book.progress(book.selected) {
            None => format!("? / {}", q.count),
            Some(p) => {
                fraction = if p.completed {
                    1.
                } else {
                    p.count as f32 / q.count as f32
                };
                let state = if p.claimed {
                    "Claimed"
                } else if p.completed {
                    "Ready to claim"
                } else if links.iter().any(|&(kind, i)| {
                    kind == "Requires" && !book.progress(i).is_some_and(|parent| parent.completed)
                }) {
                    "Locked"
                } else {
                    "Active"
                };
                format!("{} / {}    {state}", p.count, q.count)
            }
        };
        panel.label(
            draw,
            [10., 52., 276., 16.],
            &format!("{}    {progress}", name(q.event)),
            white,
        );
        draw.fill(panel.rect([10., 70., 276., 4.]), 0xff34_4855);
        if fraction > 0. {
            draw.fill(panel.rect([10., 70., 276. * fraction, 4.]), mint);
        }
        panel.label(
            draw,
            [10., 77., 276., 16.],
            &format!(
                "Reward: {} credit{}",
                q.reward,
                if q.reward == 1 { "" } else { "s" }
            ),
            gold,
        );
    } else {
        panel.label(draw, [10., 55., 276., 20.], "No quests available", white);
    }
    let relation = match links.get(book.link) {
        Some((kind, i)) => format!(
            "{} / {}    {kind}: {}",
            book.link + 1,
            links.len(),
            name(QUESTS[*i].id)
        ),
        None => "No related quests".into(),
    };
    panel.label(draw, [10., 97., 276., 16.], &relation, mint);
    for (action, label, rect) in BUTTONS {
        let enabled = match action {
            Action::Cycle => links.len() > 1,
            Action::Follow => !links.is_empty(),
            Action::Claim => book.claimable(),
            Action::Next | Action::Previous => QUESTS.len() > 1,
            _ => true,
        };
        let bg = if !enabled {
            0xff20_303c
        } else if hover == Some(action) {
            0xff47_7084
        } else if action == Action::Claim {
            0xff21_665d
        } else {
            0xff30_4759
        };
        draw.fill(panel.rect(rect), bg);
        panel.label(draw, rect, label, if enabled { white } else { 0xff94_a5af });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_hits_follow_scaled_layout() {
        for size in [
            [320., 240.],
            [640., 360.],
            [256., 144.],
            [426., 240.],
            [480., 270.],
            [854., 480.],
        ] {
            let layout = Layout::new(size);
            for (action, _, rect) in BUTTONS {
                let [x, y, w, h] = layout.rect(rect);
                assert!(x >= 0. && y >= 0. && x + w <= size[0] && y + h <= size[1]);
                assert_eq!(layout.hit([x + w / 2., y + h / 2.]), Some(action));
            }
            assert_eq!(layout.hit([0., 0.]), None);
        }
    }

    #[test]
    fn invalid_or_missing_snapshot_disables_claims() {
        for input in [
            "error",
            "0\n",
            "0\n0 0 1\n",
            "0\n1 1 1\n".repeat(QUESTS.len() + 1).as_str(),
        ] {
            assert!(decode(input.as_bytes()).is_none());
        }
        let mut book = Book::default();
        assert_eq!(book.act(Action::Claim), None);
    }

    #[test]
    fn claim_waits_for_server_and_does_not_change_credits() {
        let mut message = String::from("12\n");
        for quest in QUESTS {
            message.push_str(&format!("{} 1 0\n", quest.count));
        }
        let mut book = Book {
            snapshot: decode(message.as_bytes()),
            ..Book::default()
        };
        assert_eq!(
            book.act(Action::Claim),
            Some(format!("claim {}", QUESTS[0].id))
        );
        assert_eq!(book.act(Action::Claim), None);
        assert_eq!(book.snapshot.as_ref().unwrap().credits, 12);
        book.waiting = false;
        book.snapshot = decode(message.replace(" 1 0\n", " 1 1\n").as_bytes());
        assert_eq!(book.act(Action::Claim), None);
    }

    #[test]
    fn every_quest_and_incident_link_is_reachable() {
        let mut book = Book::default();
        for (i, q) in QUESTS.iter().enumerate() {
            assert_eq!(book.selected, i);
            let links = book.links();
            for (_, target) in links {
                let mut copy = Book {
                    selected: i,
                    link: book.link,
                    ..Book::default()
                };
                copy.act(Action::Follow);
                assert_eq!(copy.selected, target);
                assert!(
                    q.requires.contains(&QUESTS[target].id)
                        || QUESTS[target].requires.contains(&q.id)
                );
                book.act(Action::Cycle);
            }
            book.act(Action::Next);
        }
        assert_eq!(book.selected, 0);
    }
}

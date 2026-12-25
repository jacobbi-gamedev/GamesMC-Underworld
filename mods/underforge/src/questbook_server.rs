//! Only the server records gameplay events and owns the credit ledger.
//! The play channel carries requests and private views, never saved state.
use crate::quests::{self, Catalog, FINGERPRINT, Player, QUESTS};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, Holder, IPayloadContext, IPayloadHandler,
    PayloadBytes, PayloadHandleError, PayloadId, PlayerRef, Registrar, ServerHost, Tag, Text,
};
use std::sync::Arc;

pub const CHANNEL: &str = "underforge:questbook";

// Keep the versioned quest save intact, including retired rows and historical
// payouts. Tracking clients must never receive another player's quest data.
static LEDGER: AttachmentType<String> = AttachmentType {
    namespace: "underforge",
    name: "quests",
    default: String::new,
    codec: Some(AttachmentCodec {
        encode: |save| Ok([("ledger".into(), Tag::ByteArray(save.as_bytes().to_vec()))].into()),
        decode: |data| match data.get(&"ledger".into()) {
            Some(Tag::ByteArray(bytes)) if data.len() == 1 => {
                String::from_utf8(bytes.clone()).map_err(|_| AttachmentError::Decode)
            }
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: true,
    sync: false,
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Storage(AttachmentError),
    Quest(quests::Error),
    InvalidRequest,
    SequenceExhausted,
}

fn load<'a>(
    host: &mut dyn ServerHost,
    catalog: &'a Catalog,
    uuid: u128,
) -> Result<Player<'a>, Error> {
    match LEDGER
        .get_existing(host, Holder::Player(uuid))
        .map_err(Error::Storage)?
    {
        Some(save) => catalog.load(uuid, &save).map_err(Error::Quest),
        None => Ok(catalog.start(uuid)),
    }
}

fn commit(host: &mut dyn ServerHost, uuid: u128, player: &Player<'_>) -> Result<(), Error> {
    LEDGER
        .set(host, Holder::Player(uuid), player.save())
        .map_err(Error::Storage)
}

/// Only for fresh production inside the transaction that delivered the items.
/// An abort restores the sequence along with the player's inventory.
pub(crate) fn advance(
    host: &mut dyn ServerHost,
    uuid: u128,
    event: &str,
    amount: u32,
) -> Result<(), Error> {
    if amount == 0 || !QUESTS.iter().any(|q| q.event == event) {
        return Ok(());
    }
    let catalog = Catalog::generated().map_err(Error::Quest)?;
    let mut state = load(host, &catalog, uuid)?;
    let sequence = state
        .sequence()
        .checked_add(1)
        .ok_or(Error::SequenceExhausted)?;
    state
        .record(sequence, event, amount)
        .map_err(Error::Quest)?;
    commit(host, uuid, &state)
}

pub(crate) fn refused(host: &mut dyn ServerHost, player: PlayerRef) {
    eprintln!("Underforge: quest progress unavailable, production rolled back");
    let _ = player.action_bar(
        host,
        Text::literal("Could not save quest progress. Items unchanged."),
    );
}

fn request(host: &mut dyn ServerHost, sender: PlayerRef, body: &[u8]) -> Result<String, Error> {
    // One id only. No owner, progress, event, amount or reward on this wire.
    let claim = match body {
        b"view" => None,
        _ => {
            let id = body.strip_prefix(b"claim ").ok_or(Error::InvalidRequest)?;
            let quest = QUESTS
                .iter()
                .find(|q| q.id.as_bytes() == id)
                .ok_or(Error::InvalidRequest)?;
            Some(quest.id)
        }
    };
    let catalog = Catalog::generated().map_err(Error::Quest)?;
    let mut state = load(host, &catalog, sender.uuid())?;
    if let Some(id) = claim {
        match state.claim(id) {
            // The payout and its receipt are one attachment write. A stale
            // screen or a retry receives the latest view without another grant.
            Ok(_) => commit(host, sender.uuid(), &state)?,
            Err(quests::Error::AlreadyClaimed | quests::Error::Incomplete) => {}
            Err(error) => return Err(Error::Quest(error)),
        }
    }
    let mut view = format!("{}\n", state.credits());
    for quest in QUESTS {
        let row = state
            .progress(quest.id)
            .ok_or(Error::Quest(quests::Error::UnknownQuest))?;
        view.push_str(&format!(
            "{} {} {}\n",
            row.count,
            u8::from(row.completed),
            u8::from(row.claimed)
        ));
    }
    Ok(view)
}

struct Request;
struct Response;

impl IPayloadHandler for Request {
    fn handle(
        &self,
        payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let sender = context
            .player()
            .map_err(|_| PayloadHandleError::Failed("Missing questbook player".into()))?;
        let host = context
            .server_host()
            .map_err(|_| PayloadHandleError::Failed("Missing questbook server".into()))?;
        let reply = request(host, sender, &payload.0).unwrap_or_else(|_| "error".into());
        context
            .reply(&PayloadId(CHANNEL.into()), PayloadBytes(reply.into_bytes()))
            .map(drop)
            .map_err(|e| PayloadHandleError::Failed(format!("Questbook reply failed: {e:?}")))
    }
}

impl IPayloadHandler for Response {
    fn handle(
        &self,
        payload: PayloadBytes,
        _: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        crate::questbook_ui::receive(&payload.0);
        Ok(())
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    registrar
        .payload_handlers()
        .registrar(&format!("1-{FINGERPRINT}"))
        .play_bidirectional(
            PayloadId(CHANNEL.into()),
            Arc::new(Request),
            Some(Arc::new(Response)),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{prelude::PlayersHost, testing::FakeHost};

    fn join(uuid: u128, entity: u32) -> (FakeHost, PlayerRef) {
        let mut host = FakeHost::new();
        host.join(uuid, entity);
        let player = host.player(uuid).unwrap();
        (host, player)
    }

    #[test]
    fn fibre_and_wedge_commit_with_inventory_or_roll_back_together() {
        use crate::content::{generated::SOURCES, loader::Tables};
        use crate::gather::{Yield, harvest};
        use crate::work::{Refusal, item, make, parse};
        use mod_api::{HostTransaction, Identifier};

        let (mut host, player) = join(17, 1);
        let ids = ["underforge:fibre", "underforge:wedge"];
        host.registries
            .resolve_items(ids.map(|s| Identifier::parse(s).unwrap()))
            .unwrap();
        host.registries
            .item_component(ids[0], "minecraft:max_stack_size", Tag::Int(64));
        host.registries
            .item_component(ids[1], "minecraft:max_stack_size", Tag::Int(1));
        let source = Yield {
            source: SOURCES.iter().find(|s| s.id == "underforge:reed").unwrap(),
            item: item(&host, ids[0]).unwrap(),
        };
        let catalog = Catalog::generated().unwrap();
        let wedge = parse(
            r#"{"type":"underforge:work","format":1,"station":"underforge:heel","tier":0,
            "inputs":[{"id":"underforge:fibre","count":3}],
            "result":{"id":"underforge:wedge","count":1},"time":80}"#,
            &Tables::GENERATED,
        )
        .unwrap();
        let aborted = host.transaction(|host, tx| {
            assert_eq!(harvest(host, tx, player, source, 1, None), Ok(1));
            Err::<(), _>(())
        });
        assert!(aborted.is_err());
        assert!(host.players.get(17).unwrap().slots.is_empty());
        assert!(host.attachments.to_nbt().is_empty());
        for n in 1..=3 {
            let taken = host.transaction(|host, tx| harvest(host, tx, player, source, 1, None));
            assert_eq!(taken, Ok(1));
            let state = load(&mut host, &catalog, 17).unwrap();
            assert_eq!(state.sequence(), n);
            assert_eq!(state.progress("underforge:reed").unwrap().count, n as u32);
        }
        let saved = host.attachments.to_nbt();
        LEDGER
            .set(
                &mut host as &mut dyn ServerHost,
                Holder::Player(17),
                "future".into(),
            )
            .unwrap();
        assert_eq!(make(&mut host, 17, &wedge), Err(Refusal::QuestUnavailable));
        let held = &host.players.get(17).unwrap().slots[&0];
        assert_eq!((held.item(), held.count()), (source.item, 3));
        host.attachments = Default::default();
        host.attachments.read_saved_over(saved);
        assert!(make(&mut host, 17, &wedge).is_ok());
        assert!(matches!(
            make(&mut host, 17, &wedge),
            Err(Refusal::Missing { .. })
        ));
        let state = load(&mut host, &catalog, 17).unwrap();
        assert_eq!(state.sequence(), 4);
        assert!(state.progress("underforge:first_wedge").unwrap().completed);
    }

    #[test]
    fn private_view_and_claim_survive_two_reconnects() {
        let (mut host, player) = join(17, 1);
        let root = QUESTS.iter().find(|q| q.requires.is_empty()).unwrap();
        let claim = format!("claim {}", root.id);
        advance(&mut host, player.uuid(), root.event, root.count).unwrap();
        let ready = request(&mut host, player, b"view").unwrap();
        let (mut next, returning) = join(17, 2);
        next.attachments.read_saved_over(host.attachments.to_nbt());
        assert_eq!(request(&mut next, returning, b"view").unwrap(), ready);
        let paid = request(&mut next, returning, claim.as_bytes()).unwrap();
        assert_eq!(paid.lines().next().unwrap(), root.reward.to_string());
        assert_eq!(
            request(&mut next, returning, claim.as_bytes()).unwrap(),
            paid
        );
        let saved = next.attachments.to_nbt();
        let (mut last, again) = join(17, 3);
        last.attachments.read_saved_over(saved.clone());
        assert_eq!(request(&mut last, again, b"view").unwrap(), paid);
        assert_eq!(request(&mut last, again, claim.as_bytes()).unwrap(), paid);
        assert_eq!(last.attachments.to_nbt(), saved);
    }

    #[test]
    fn clients_cannot_supply_progress_ownership_or_payment() {
        let (mut host, player) = join(17, 1);
        let initial = host.attachments.to_nbt();
        let empty = request(&mut host, player, b"view").unwrap();
        for invalid in [
            "record gather_fibre 3",
            "view 99",
            "claim underforge:reed 99",
            "claim underforge:missing",
        ] {
            assert_eq!(
                request(&mut host, player, invalid.as_bytes()),
                Err(Error::InvalidRequest)
            );
        }
        for quest in QUESTS {
            let claim = format!("claim {}", quest.id);
            assert_eq!(request(&mut host, player, claim.as_bytes()).unwrap(), empty);
        }
        assert_eq!(host.attachments.to_nbt(), initial);
    }

    #[test]
    fn foreign_saves_are_never_reset_or_disclosed() {
        let (mut host, player) = join(17, 1);
        let root = QUESTS.iter().find(|q| q.requires.is_empty()).unwrap();
        advance(&mut host, player.uuid(), root.event, root.count).unwrap();
        let saved = host.attachments.to_nbt();
        let (mut other, stranger) = join(42, 2);
        other.attachments.read_saved_over(saved.clone());
        assert_eq!(
            request(&mut other, stranger, b"view"),
            Err(Error::Quest(quests::Error::WrongPlayer))
        );
        assert_eq!(other.attachments.to_nbt(), saved);
    }
}

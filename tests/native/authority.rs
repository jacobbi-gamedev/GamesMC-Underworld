//! Test-only server adapter for one owner and one level-wide counter.
//! FakeHost shares its attachment map across holders. This fixture exercises
//! the handler after dispatch, without simulating network delivery.
#![forbid(unsafe_code)]

use mod_api::testing::FakeHost;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, Compound, Holder, HostTransaction,
    ServerHost, Tag, Text,
};

const OWNER: u128 = 31;
const VISITOR: u128 = 32;

// Each accepted pulse increments the count by one. The count doubles as
// the last accepted sequence number, including after a save and reload.
static PULSES: AttachmentType<i32> = AttachmentType {
    namespace: "underforge",
    name: "fixture_pulses",
    default: || 0,
    codec: Some(AttachmentCodec {
        encode: |count| {
            if *count < 0 {
                return Err(AttachmentError::Encode);
            }
            Ok([
                ("version".into(), Tag::Int(1)),
                ("count".into(), Tag::Int(*count)),
            ]
            .into())
        },
        decode: |data: &Compound| match (data.get(&"version".into()), data.get(&"count".into())) {
            (Some(Tag::Int(1)), Some(Tag::Int(n))) if *n >= 0 => Ok(*n),
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: false,
    sync: false,
};

#[derive(Debug, PartialEq, Eq)]
enum Rejection {
    Forbidden,
    Sequence,
    Storage(AttachmentError),
    Unavailable,
}

// The payload supplies only a sequence. Identity comes from the current
// server action and the required owner is server configuration.
fn pulse(host: &mut dyn ServerHost, sequence: i32) -> Result<(), Rejection> {
    let player = host
        .players()
        .acting_player()
        .filter(|player| player.uuid() == OWNER)
        .ok_or(Rejection::Forbidden)?;
    host.transaction(|host, _| {
        let last = PULSES
            .get_existing(host, Holder::Level)
            .map_err(Rejection::Storage)?
            .unwrap_or_default();
        if last.checked_add(1) != Some(sequence) {
            return Err(Rejection::Sequence);
        }
        PULSES
            .set(host, Holder::Level, sequence)
            .map_err(Rejection::Storage)?;
        match player.action_bar(host, Text::literal("Pulse recorded")) {
            Ok(true) => Ok(()),
            _ => Err(Rejection::Unavailable),
        }
    })
}

fn server() -> FakeHost {
    let mut host = FakeHost::new();
    host.join(OWNER, 1);
    host.join(VISITOR, 2);
    host
}

#[test]
fn rejected_messages_never_create_state_or_notify_either_player() {
    let mut host = server();
    let initial = host.attachments.to_nbt();
    assert_eq!(pulse(&mut host, 1), Err(Rejection::Forbidden));
    host.players.acting = Some(VISITOR);
    assert_eq!(pulse(&mut host, 1), Err(Rejection::Forbidden));
    host.players.acting = Some(OWNER);
    for sequence in [-1, 0, 2, i32::MAX] {
        assert_eq!(pulse(&mut host, sequence), Err(Rejection::Sequence));
    }
    assert_eq!(host.attachments.to_nbt(), initial);
    for id in [OWNER, VISITOR] {
        assert!(host.players.get(id).unwrap().action_bar.is_empty());
    }
}

#[test]
fn accepted_pulses_apply_once_even_across_a_reload() {
    let mut host = server();
    host.players.acting = Some(OWNER);
    pulse(&mut host, 1).unwrap();
    let saved = host.attachments.to_nbt();
    assert_eq!(pulse(&mut host, 1), Err(Rejection::Sequence));
    host.players.acting = Some(VISITOR);
    assert_eq!(pulse(&mut host, 2), Err(Rejection::Forbidden));
    assert_eq!(host.attachments.to_nbt(), saved);
    assert_eq!(
        host.players.get(OWNER).unwrap().action_bar,
        vec![Text::literal("Pulse recorded")]
    );
    assert!(host.players.get(VISITOR).unwrap().action_bar.is_empty());

    let mut restored = server();
    restored.attachments.read_saved_over(saved.clone());
    restored.players.acting = Some(OWNER);
    assert_eq!(pulse(&mut restored, 1), Err(Rejection::Sequence));
    assert_eq!(restored.attachments.to_nbt(), saved);
    pulse(&mut restored, 2).unwrap();
    assert_eq!(pulse(&mut restored, 1), Err(Rejection::Sequence));
    assert_eq!(pulse(&mut restored, 2), Err(Rejection::Sequence));
    assert_eq!(restored.players.get(OWNER).unwrap().action_bar.len(), 1);
    let server: &mut dyn ServerHost = &mut restored;
    assert_eq!(PULSES.get_existing(server, Holder::Level), Ok(Some(2)));
}

#[test]
fn unknown_attachment_version_survives_a_refused_action_unchanged() {
    let mut host = server();
    host.players.acting = Some(OWNER);
    // Let the SDK construct its own save envelope for a future writer.
    let future = AttachmentType {
        namespace: PULSES.namespace,
        name: PULSES.name,
        default: || 0,
        codec: Some(AttachmentCodec {
            encode: |n| {
                Ok([
                    ("version".into(), Tag::Int(2)),
                    ("count".into(), Tag::Int(*n)),
                ]
                .into())
            },
            decode: |_| Err(AttachmentError::Decode),
        }),
        copy_on_death: false,
        sync: false,
    };
    let mut writer = FakeHost::new();
    future
        .set(&mut writer as &mut dyn ServerHost, Holder::Level, 7)
        .unwrap();
    let saved = writer.attachments.to_nbt();
    host.attachments.read_saved_over(saved.clone());
    assert_eq!(
        pulse(&mut host, 8),
        Err(Rejection::Storage(AttachmentError::Decode))
    );
    assert_eq!(host.attachments.to_nbt(), saved);
    assert!(host.players.get(OWNER).unwrap().action_bar.is_empty());
}

use underforge_storage::{
    PreviewError,
    index::{Index, Slot, SlotId},
    planner::{Catalog, Recipe},
    preview,
};

#[test]
fn preview_reads_only_free_stock_and_requires_a_coherent_snapshot() {
    let mut index = Index::default();
    let id = SlotId {
        inventory: 7,
        generation: 1,
        slot: 2,
    };
    let slot = Slot {
        key: 1,
        count: 10,
        minimum: 4,
        reserved: 3,
        priority: 0,
        revision: 1,
    };
    index.update(id, slot).unwrap();
    let catalog = Catalog::new(vec![Recipe {
        output: 2,
        amount: 1,
        inputs: vec![(1, 3)],
    }])
    .unwrap();
    let plan = preview(&index, &catalog, 2, 1).unwrap();
    assert_eq!(plan.plan.withdrawals, vec![(1, 3)]);
    assert_eq!(plan.sources, vec![(1, id, 3)]);
    assert_eq!(index.select(1, 3).unwrap(), vec![(id, 3)]);
    assert!(matches!(
        preview(&index, &catalog, 2, 2),
        Err(PreviewError::Planning(_))
    ));
    assert_eq!(index.free(1), 3);
    assert!(
        index
            .update(
                id,
                Slot {
                    revision: 3,
                    ..slot
                }
            )
            .is_err()
    );
    assert!(matches!(
        preview(&index, &catalog, 2, 1),
        Err(PreviewError::NeedsRescan)
    ));
}

#[test]
fn shared_slot_budget_applies_across_different_ingredients() {
    use underforge_storage::index::IndexError;
    let mut index = Index::default();
    for slot in 0..513 {
        index
            .update(
                SlotId {
                    inventory: 1,
                    generation: 1,
                    slot,
                },
                Slot {
                    key: slot % 2,
                    count: 1,
                    minimum: 0,
                    reserved: 0,
                    priority: 0,
                    revision: 1,
                },
            )
            .unwrap();
    }
    for n in [256, 257] {
        let catalog = Catalog::new(vec![Recipe {
            output: 2,
            amount: 1,
            inputs: vec![(0, n), (1, 256)],
        }])
        .unwrap();
        let result = preview(&index, &catalog, 2, 1);
        if n == 256 {
            assert_eq!(result.unwrap().sources.len(), 512);
        } else {
            assert!(matches!(
                result,
                Err(PreviewError::Selection(IndexError::SlotLimit))
            ));
        }
    }
}

mod support;

use fenestra_ui_ir::prototype::{PropertyId, PropertyValue};
use fenestra_ui_runtime::prototype::{TransactionErrorKind, UiRuntime};

use support::{KEY, LIST, VALUE, WIDTH, capacity, construction};

#[test]
fn direct_errors_follow_node_property_type_priority() {
    let mut runtime = UiRuntime::new(construction(), capacity()).unwrap();
    let root = runtime.committed().root();
    let foreign = UiRuntime::new(construction(), capacity()).unwrap();
    let mut missing_node = runtime.begin_transaction();
    missing_node
        .set_property(
            foreign.committed().root(),
            PropertyId::new(u32::MAX),
            PropertyValue::Bool(false),
        )
        .unwrap();
    assert_eq!(
        runtime.commit(missing_node).unwrap_err().kind(),
        TransactionErrorKind::MissingNode
    );

    let mut unknown_property = runtime.begin_transaction();
    unknown_property
        .set_property(root, PropertyId::new(u32::MAX), PropertyValue::Bool(false))
        .unwrap();
    assert_eq!(
        runtime.commit(unknown_property).unwrap_err().kind(),
        TransactionErrorKind::UnknownProperty
    );

    let mut wrong_type = runtime.begin_transaction();
    wrong_type
        .set_property(root, WIDTH, PropertyValue::Bool(false))
        .unwrap();
    assert_eq!(
        runtime.commit(wrong_type).unwrap_err().kind(),
        TransactionErrorKind::PropertyTypeMismatch
    );
}

#[test]
fn keyed_errors_follow_fragment_key_property_type_priority() {
    let mut runtime = UiRuntime::new(construction(), capacity()).unwrap();
    let committed = runtime.committed();
    let list = committed.fragment(committed.root(), LIST).unwrap();
    let missing_key = u64::MAX;

    let mut update_missing = runtime.begin_transaction();
    update_missing
        .update_keyed(
            list,
            missing_key,
            PropertyId::new(u32::MAX),
            PropertyValue::Bool(false),
        )
        .unwrap();
    assert_eq!(
        runtime.commit(update_missing).unwrap_err().kind(),
        TransactionErrorKind::MissingKey
    );

    let mut update_unknown = runtime.begin_transaction();
    update_unknown
        .update_keyed(
            list,
            KEY,
            PropertyId::new(u32::MAX),
            PropertyValue::Bool(false),
        )
        .unwrap();
    assert_eq!(
        runtime.commit(update_unknown).unwrap_err().kind(),
        TransactionErrorKind::UnknownProperty
    );

    let mut update_type = runtime.begin_transaction();
    update_type
        .update_keyed(list, KEY, VALUE, PropertyValue::Bool(false))
        .unwrap();
    assert_eq!(
        runtime.commit(update_type).unwrap_err().kind(),
        TransactionErrorKind::PropertyTypeMismatch
    );
}

#[test]
fn duplicate_and_missing_keys_win_before_indices() {
    let mut runtime = UiRuntime::new(construction(), capacity()).unwrap();
    let committed = runtime.committed();
    let list = committed.fragment(committed.root(), LIST).unwrap();
    let mut duplicate = runtime.begin_transaction();
    duplicate.insert_keyed(list, KEY, usize::MAX).unwrap();
    assert_eq!(
        runtime.commit(duplicate).unwrap_err().kind(),
        TransactionErrorKind::DuplicateKey
    );

    let mut missing = runtime.begin_transaction();
    missing.move_keyed(list, u64::MAX, usize::MAX).unwrap();
    assert_eq!(
        runtime.commit(missing).unwrap_err().kind(),
        TransactionErrorKind::MissingKey
    );
}

#[test]
fn stale_base_wins_before_invalid_operations() {
    let mut runtime = UiRuntime::new(construction(), capacity()).unwrap();
    let root = runtime.committed().root();
    let mut stale = runtime.begin_transaction();
    stale
        .set_property(root, PropertyId::new(u32::MAX), PropertyValue::Bool(false))
        .unwrap();
    let mut winner = runtime.begin_transaction();
    winner
        .set_property(root, WIDTH, PropertyValue::ScalarI32(200))
        .unwrap();
    drop(runtime.commit(winner).unwrap());

    let error = runtime.commit(stale).unwrap_err();

    assert_eq!(error.kind(), TransactionErrorKind::StaleBase);
    assert_eq!(error.operation_index(), None);
}

#[test]
fn semantic_errors_win_before_apply_time_capacity() {
    let limits = capacity().with_live_nodes(6);
    let mut runtime = UiRuntime::new(construction(), limits).unwrap();
    let committed = runtime.committed();
    let list = committed.fragment(committed.root(), LIST).unwrap();
    let mut duplicate = runtime.begin_transaction();
    duplicate.insert_keyed(list, KEY, 2).unwrap();

    assert_eq!(
        runtime.commit(duplicate).unwrap_err().kind(),
        TransactionErrorKind::DuplicateKey
    );
}

#[test]
fn diagnostics_keep_values_and_physical_identities_private() {
    let mut runtime = UiRuntime::new(construction(), capacity()).unwrap();
    let committed = runtime.committed();
    let list = committed.fragment(committed.root(), LIST).unwrap();
    let mut transaction = runtime.begin_transaction();
    transaction
        .update_keyed(list, KEY, VALUE, PropertyValue::Bool(false))
        .unwrap();
    let error = runtime.commit(transaction).unwrap_err();
    let debug = format!("{error:?}");
    let display = error.to_string();

    assert!(!debug.contains("false"));
    assert!(!display.contains("false"));
    assert_eq!(format!("{list:?}"), "FragmentId(..)");
}

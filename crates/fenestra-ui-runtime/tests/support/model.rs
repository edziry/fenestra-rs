use std::collections::HashMap;

use fenestra_ui_ir::prototype::{PropertyValue, ValidatedConstruction};
use fenestra_ui_runtime::prototype::CommittedRuntimeSnapshot;

use super::{KEY, LIST, NESTED_KEY, NESTED_LIST, SECOND_KEY, VALUE, WIDTH};

#[derive(Clone, Debug, Eq, PartialEq)]
struct CleanMember {
    key: u64,
    value: PropertyValue,
}

struct CleanState {
    root_width: PropertyValue,
    members: Vec<CleanMember>,
}

pub struct CleanModel {
    construction: ValidatedConstruction,
    root_width: Option<PropertyValue>,
    keys: Vec<u64>,
    member_values: HashMap<u64, PropertyValue>,
}

impl CleanModel {
    pub fn from_construction(construction: &ValidatedConstruction) -> Self {
        let region = construction.region(LIST).expect("list should resolve");
        Self {
            construction: construction.clone(),
            root_width: None,
            keys: region.initial_keys().map(|key| key.value()).collect(),
            member_values: HashMap::new(),
        }
    }

    pub fn set_root_width(&mut self, value: i32) {
        self.root_width = Some(PropertyValue::ScalarI32(value));
    }

    pub fn insert(&mut self, key: u64, final_index: usize) {
        self.keys.insert(final_index, key);
    }

    pub fn move_key(&mut self, key: u64, final_index: usize) {
        let old_index = self
            .keys
            .iter()
            .position(|candidate| *candidate == key)
            .expect("model key should exist");
        let key = self.keys.remove(old_index);
        self.keys.insert(final_index, key);
    }

    pub fn update(&mut self, key: u64, value: i32) {
        assert!(self.keys.contains(&key), "model key should exist");
        self.member_values
            .insert(key, PropertyValue::ScalarI32(value));
    }

    pub fn remove(&mut self, key: u64) {
        let index = self
            .keys
            .iter()
            .position(|candidate| *candidate == key)
            .expect("model key should exist");
        self.keys.remove(index);
        self.member_values.remove(&key);
    }

    pub fn assert_matches(&self, committed: &CommittedRuntimeSnapshot) {
        let expected = self.reconstruct();
        let root = committed.root();
        let list = committed.fragment(root, LIST).expect("list should be live");
        assert_eq!(committed.property(root, WIDTH), Some(&expected.root_width));
        let actual = committed.keyed_members(list).unwrap().collect::<Vec<_>>();
        assert_eq!(
            actual.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            expected
                .members
                .iter()
                .map(|member| member.key)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            committed.children(root).unwrap()[1..],
            actual.iter().map(|(_, node)| *node).collect::<Vec<_>>()
        );
        for (member, (_, node)) in expected.members.iter().zip(actual) {
            assert_eq!(committed.property(node, VALUE), Some(&member.value));
            let nested = committed
                .fragment(node, NESTED_LIST)
                .expect("nested fragment should be rebuilt");
            assert!(committed.keyed_member(nested, NESTED_KEY).is_some());
        }
    }

    pub fn initial_keys_are_present(&self) {
        assert_eq!(self.keys, vec![KEY, SECOND_KEY]);
    }

    fn reconstruct(&self) -> CleanState {
        let root = self.construction.root_factory();
        let repeat = self
            .construction
            .region(LIST)
            .expect("list should resolve")
            .repeat_body();
        let root_width = self.root_width.clone().unwrap_or_else(|| {
            root.effective_value(WIDTH)
                .expect("root width should resolve")
                .clone()
        });
        let members = self
            .keys
            .iter()
            .map(|key| CleanMember {
                key: *key,
                value: self.member_values.get(key).cloned().unwrap_or_else(|| {
                    repeat
                        .effective_value(VALUE)
                        .expect("member value should resolve")
                        .clone()
                }),
            })
            .collect();
        CleanState {
            root_width,
            members,
        }
    }
}

use fenestra_ui_ir::prototype::{PropertyValue, ValidatedConstruction};
use fenestra_ui_runtime::prototype::CommittedRuntimeSnapshot;

use super::{KEY, LIST, NESTED_KEY, NESTED_LIST, SECOND_KEY, VALUE, WIDTH};

#[derive(Clone, Debug, Eq, PartialEq)]
struct CleanMember {
    key: u64,
    value: PropertyValue,
}

pub struct CleanModel {
    root_width: PropertyValue,
    default_member_value: PropertyValue,
    members: Vec<CleanMember>,
}

impl CleanModel {
    pub fn from_construction(construction: &ValidatedConstruction) -> Self {
        let root = construction.root_factory();
        let region = construction.region(LIST).expect("list should resolve");
        let default_member_value = region
            .repeat_body()
            .effective_value(VALUE)
            .expect("member value should resolve")
            .clone();
        Self {
            root_width: root
                .effective_value(WIDTH)
                .expect("root width should resolve")
                .clone(),
            members: region
                .initial_keys()
                .map(|key| CleanMember {
                    key: key.value(),
                    value: default_member_value.clone(),
                })
                .collect(),
            default_member_value,
        }
    }

    pub fn set_root_width(&mut self, value: i32) {
        self.root_width = PropertyValue::ScalarI32(value);
    }

    pub fn insert(&mut self, key: u64, final_index: usize) {
        self.members.insert(
            final_index,
            CleanMember {
                key,
                value: self.default_member_value.clone(),
            },
        );
    }

    pub fn move_key(&mut self, key: u64, final_index: usize) {
        let old_index = self
            .members
            .iter()
            .position(|member| member.key == key)
            .expect("model key should exist");
        let member = self.members.remove(old_index);
        self.members.insert(final_index, member);
    }

    pub fn update(&mut self, key: u64, value: i32) {
        self.members
            .iter_mut()
            .find(|member| member.key == key)
            .expect("model key should exist")
            .value = PropertyValue::ScalarI32(value);
    }

    pub fn remove(&mut self, key: u64) {
        let index = self
            .members
            .iter()
            .position(|member| member.key == key)
            .expect("model key should exist");
        self.members.remove(index);
    }

    pub fn assert_matches(&self, committed: &CommittedRuntimeSnapshot) {
        let root = committed.root();
        let list = committed.fragment(root, LIST).expect("list should be live");
        assert_eq!(committed.property(root, WIDTH), Some(&self.root_width));
        let actual = committed.keyed_members(list).unwrap().collect::<Vec<_>>();
        assert_eq!(
            actual.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            self.members
                .iter()
                .map(|member| member.key)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            committed.children(root).unwrap()[1..],
            actual.iter().map(|(_, node)| *node).collect::<Vec<_>>()
        );
        for (expected, (_, node)) in self.members.iter().zip(actual) {
            assert_eq!(committed.property(node, VALUE), Some(&expected.value));
            let nested = committed
                .fragment(node, NESTED_LIST)
                .expect("nested fragment should be rebuilt");
            assert!(committed.keyed_member(nested, NESTED_KEY).is_some());
        }
    }

    pub fn initial_keys_are_present(&self) {
        assert_eq!(
            self.members
                .iter()
                .map(|member| member.key)
                .collect::<Vec<_>>(),
            vec![KEY, SECOND_KEY]
        );
    }
}

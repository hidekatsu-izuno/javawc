//! Indexed annotation trees for class-file readers. An element and its
//! value share an index, including the children of nested annotations.
use super::*;
use crate::java::classfile::{
    AnnotationValue as Value, ModelAnnotation, ModelOwner, RuntimeAnnotation,
};
use std::collections::HashMap;

pub const NODE: i32 = 5;
pub const VISIBLE: i32 = 10;
pub const INVISIBLE: i32 = 11;
pub const TAG: i32 = 12;
pub const LOW: i32 = 13;
pub const HIGH: i32 = 14;
pub const VALUE: i32 = 15;
pub const VISIBLE_PARAMETERS: i32 = 16;
pub const INVISIBLE_PARAMETERS: i32 = 17;
pub const DEFAULT_VALUE: i32 = 18;
pub const VISIBLE_TYPES: i32 = 19;
pub const INVISIBLE_TYPES: i32 = 20;
pub const TARGET_KIND: i32 = 21;
pub const TARGET_FIRST: i32 = 22;
pub const TARGET_SECOND: i32 = 23;
pub const PATH_LEN: i32 = 24;
pub const RANGE_LEN: i32 = 25;
pub const ELEMENT_NAME_INDEX: i32 = 26;
pub const TYPE_INDEX: i32 = 27;
pub const CONSTANT_INDEX: i32 = 28;
pub const PATH_BASE: i32 = 256;
pub const RANGE_BASE: i32 = 0x20000;
pub const CHILD: i32 = 0x10000;

#[derive(Default)]
struct Node {
    name: Vec<u16>,
    descriptor: Vec<u16>,
    text: Vec<u16>,
    name_index: u16,
    type_index: u16,
    constant_index: u16,
    tag: u8,
    bits: u64,
    children: Vec<i32>,
}

#[derive(Default)]
pub(super) struct Table {
    roots: HashMap<(i32, usize, i32), i32>,
    nodes: Vec<Node>,
    targets: HashMap<i32, Vec<i32>>,
}
impl Table {
    pub(super) fn new(attributes: &mut ModelAttributes) -> Self {
        let mut table = Self::default();
        let group = |items: Vec<RuntimeAnnotation>| {
            Value::Array(items.into_iter().map(Value::Annotation).collect())
        };
        for (owner, annotation, indices) in attributes.annotations.drain(..) {
            let mut refs = indices.into_iter();
            let (category, index) = match owner {
                ModelOwner::Class => (CLASS, 0),
                ModelOwner::Component(i) => (COMPONENT, i),
                ModelOwner::Field(i) => (FIELD, i),
                ModelOwner::Method(i) => (METHOD, i),
            };
            let (property, value) = match annotation {
                ModelAnnotation::Declaration(visible, items) => {
                    (if visible { VISIBLE } else { INVISIBLE }, group(items))
                }
                ModelAnnotation::Parameters(visible, parameters) => (
                    if visible {
                        VISIBLE_PARAMETERS
                    } else {
                        INVISIBLE_PARAMETERS
                    },
                    Value::Array(parameters.into_iter().map(group).collect()),
                ),
                ModelAnnotation::Types(visible, items) => {
                    table.types(
                        category,
                        index,
                        visible,
                        items.into_iter().map(Into::into),
                        &mut refs,
                    );
                    continue;
                }
                ModelAnnotation::Default(value) => (DEFAULT_VALUE, value),
            };
            let root = table.add("", 0, value, &mut refs);
            debug_assert!(refs.next().is_none());
            table.roots.insert((category, index, property), root);
        }
        for (index, code) in attributes.code.iter_mut().enumerate() {
            for (visible, items, indices) in code.type_annotations.drain(..) {
                table.types(
                    CODE,
                    index,
                    visible,
                    items.into_iter(),
                    &mut indices.into_iter(),
                );
            }
        }
        table
    }

    fn types(
        &mut self,
        category: i32,
        index: usize,
        visible: bool,
        items: impl Iterator<Item = crate::java::classfile::ModelTypeAnnotation>,
        refs: &mut impl Iterator<Item = u16>,
    ) {
        use crate::java::classfile::TypePathStep::*;
        let mut group = Node::default();
        for item in items {
            let child = self.add("", 0, Value::Annotation(item.annotation), refs);
            let mut data = vec![
                item.ordinal as i32,
                item.first as i32,
                item.second as i32,
                item.path.len() as i32,
                item.ranges.len() as i32,
            ];
            data.extend(item.path.into_iter().map(|step| match step {
                Array => 0,
                Inner => 1,
                Wildcard => 2,
                Argument(i) => 3 | (i32::from(i) << 8),
            }));
            for (start, end, slot) in item.ranges {
                data.extend([i32::from(start), i32::from(end), i32::from(slot)]);
            }
            self.targets.insert(child, data);
            group.children.push(child);
        }
        debug_assert!(refs.next().is_none());
        self.roots.insert(
            (
                category,
                index,
                if visible {
                    VISIBLE_TYPES
                } else {
                    INVISIBLE_TYPES
                },
            ),
            self.nodes.len() as i32,
        );
        self.nodes.push(group);
    }
    // Consume the operands in exactly the order read by the annotation decoder.
    // In particular a nested annotation starts with its own type index.
    fn add(
        &mut self,
        name: &str,
        name_index: u16,
        value: Value,
        refs: &mut impl Iterator<Item = u16>,
    ) -> i32 {
        let mut node = Node {
            name: name.encode_utf16().collect(),
            name_index,
            ..Default::default()
        };
        if matches!(
            value,
            Value::Enum { .. } | Value::Class(_) | Value::Annotation(_)
        ) {
            node.type_index = refs.next().expect("annotation type index");
        }
        if !matches!(
            value,
            Value::Class(_) | Value::Annotation(_) | Value::Array(_)
        ) {
            node.constant_index = refs.next().expect("annotation constant index");
        }
        (node.tag, node.bits) = match value {
            Value::Integer(n) => (b'I', n as u64),
            Value::Narrow(t, n) => (t, n as u64),
            Value::Boolean(b) => (b'Z', u64::from(b)),
            Value::Long(n) => (b'J', n as u64),
            Value::Double(bits) => (b'D', bits),
            Value::Float(bits) => (b'F', u64::from(bits)),
            Value::String(s) => {
                node.text = s;
                (b's', 0)
            }
            Value::Enum { descriptor, name } => {
                node.descriptor = descriptor.encode_utf16().collect();
                node.text = name.encode_utf16().collect();
                (b'e', 0)
            }
            Value::Class(d) => {
                node.descriptor = d.encode_utf16().collect();
                (b'c', 0)
            }
            Value::Annotation(a) => {
                node.descriptor = a.descriptor.encode_utf16().collect();
                node.children = a
                    .elements
                    .into_iter()
                    .map(|(key, v)| {
                        self.add(&key, refs.next().expect("annotation name index"), v, refs)
                    })
                    .collect();
                (b'@', 0)
            }
            Value::Array(items) => {
                node.children = items
                    .into_iter()
                    .map(|v| self.add("", 0, v, refs))
                    .collect();
                (b'[', 0)
            }
        };
        let index = self.nodes.len() as i32;
        self.nodes.push(node);
        index
    }
    pub(super) fn root(&self, category: i32, index: usize, property: i32) -> Option<i32> {
        self.roots.get(&(category, index, property)).copied()
    }
    pub(super) fn number(&self, index: usize, property: i32) -> Option<i32> {
        let node = self.nodes.get(index)?;
        Some(match property {
            TARGET_KIND..=RANGE_LEN => *self
                .targets
                .get(&(index as i32))?
                .get((property - TARGET_KIND) as usize)?,
            p if p >= RANGE_BASE => {
                let data = self.targets.get(&(index as i32))?;
                *data.get(5 + data[3] as usize + (p - RANGE_BASE) as usize)?
            }
            p if (PATH_BASE..CHILD).contains(&p) => *self
                .targets
                .get(&(index as i32))?
                .get(5 + (p - PATH_BASE) as usize)?,
            ELEMENT_NAME_INDEX => i32::from(node.name_index),
            TYPE_INDEX => i32::from(node.type_index),
            CONSTANT_INDEX => i32::from(node.constant_index),
            COUNT => node.children.len() as i32,
            TAG => i32::from(node.tag),
            LOW => node.bits as i32,
            HIGH => (node.bits >> 32) as i32,
            p if p >= CHILD => *node.children.get((p - CHILD) as usize)?,
            _ => return None,
        })
    }
    pub(super) fn text(&self, index: usize, property: i32) -> Option<&[u16]> {
        let node = self.nodes.get(index)?;
        Some(match property {
            NAME => &node.name,
            DESCRIPTOR => &node.descriptor,
            VALUE => &node.text,
            _ => return None,
        })
    }
}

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
pub const CHILD: i32 = 0x10000;

#[derive(Default)]
struct Node {
    name: Vec<u16>,
    descriptor: Vec<u16>,
    text: Vec<u16>,
    tag: u8,
    bits: u64,
    children: Vec<i32>,
}

#[derive(Default)]
pub(super) struct Table {
    roots: HashMap<(i32, usize, i32), i32>,
    nodes: Vec<Node>,
}
impl Table {
    pub(super) fn new(attributes: &mut ModelAttributes) -> Self {
        let mut table = Self::default();
        let group = |items: Vec<RuntimeAnnotation>| {
            Value::Array(items.into_iter().map(Value::Annotation).collect())
        };
        for (owner, annotation) in attributes.annotations.drain(..) {
            let (category, index) = match owner {
                ModelOwner::Class => (CLASS, 0),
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
                ModelAnnotation::Default(value) => (DEFAULT_VALUE, value),
            };
            let root = table.add("", value);
            table.roots.insert((category, index, property), root);
        }
        table
    }
    fn add(&mut self, name: &str, value: Value) -> i32 {
        let mut node = Node {
            name: name.encode_utf16().collect(),
            ..Default::default()
        };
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
                    .map(|(key, v)| self.add(&key, v))
                    .collect();
                (b'@', 0)
            }
            Value::Array(items) => {
                node.children = items.into_iter().map(|v| self.add("", v)).collect();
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

//! Lossless verification types for the public StackMapTable view.
use crate::java::classfile::{ClassFile, STATIC};
use crate::wasm::bytecode::{Signature, Value};
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeSet, sync::Arc};

pub const COUNT: i32 = 64;
pub const FRAME_TYPE: i32 = 65;
pub const TARGET: i32 = 66;
pub const LOCALS: i32 = 67;
pub const STACK: i32 = 68;
pub const LOCAL_TYPE: i32 = 69;
pub const STACK_TYPE: i32 = 70;
// Preserve the existing tag queries for previously compiled guests.
pub const LOCAL_INDEX: i32 = 76;
pub const STACK_INDEX: i32 = 77;

#[derive(Clone)]
pub(super) enum Item {
    Simple(u8),
    Object(Arc<str>, u16),
    New(u16),
}

pub(super) struct Frame {
    tag: u8,
    pub(super) pc: usize,
    pub(super) locals: Arc<[Item]>,
    pub(super) stack: Vec<Item>,
}

#[derive(Default)]
pub struct Table {
    pub(super) frames: Vec<Frame>,
    pub(super) labels: BTreeSet<usize>,
}

impl Table {
    pub fn read(class: &ClassFile, this_index: u16, method: usize) -> Result<Self> {
        let method = &class.methods[method];
        let code = method.code.as_ref().context("no Code")?;
        let mut result = Self::default();
        if code.stack_map.is_none() {
            return Ok(result);
        }
        let initial = initial_locals(class, method, this_index)?;
        let mut previous: Arc<[Item]> = initial.as_slice().into();
        let labels = &mut result.labels;
        code.visit_stack_maps(
            initial,
            |input| {
                Ok(match input.u8()? {
                    tag @ 0..=6 => Item::Simple(tag),
                    7 => {
                        let index = input.u16()?;
                        Item::Object(class.class_ref(index)?.into(), index)
                    }
                    8 => {
                        let pc = input.u16()?;
                        ensure!(
                            usize::from(pc) < code.bytes.len(),
                            "invalid uninitialized offset"
                        );
                        labels.insert(usize::from(pc));
                        Item::New(pc)
                    }
                    tag => bail!("invalid verification type {tag}"),
                })
            },
            Ok,
            |tag, pc, locals, stack| {
                if matches!(tag,248..=250|252..=255) {
                    previous = locals.into();
                }
                result.frames.push(Frame {
                    tag,
                    pc,
                    locals: previous.clone(),
                    stack,
                });
                Ok(())
            },
        )?;
        result.labels.extend(result.frames.iter().map(|f| f.pc));
        Ok(result)
    }

    // Two unsigned u2 indices select a frame and its local or stack entry.
    fn item(&self, category: i32, index: i32) -> Option<&Item> {
        let frame = self.frames.get((index as u32 >> 16) as usize)?;
        let values = if matches!(category, LOCAL_TYPE | LOCAL_INDEX) {
            frame.locals.as_ref()
        } else {
            &frame.stack
        };
        values.get((index & 0xffff) as usize)
    }

    pub fn number(&self, category: i32, index: i32) -> Option<i32> {
        if category == COUNT {
            return Some(self.frames.len() as i32);
        }
        if matches!(category, LOCAL_INDEX | STACK_INDEX) {
            return match self.item(category, index)? {
                Item::Object(_, index) => Some(i32::from(*index)),
                _ => None,
            };
        }
        if matches!(category, LOCAL_TYPE | STACK_TYPE) {
            return Some(match self.item(category, index)? {
                Item::Simple(tag) => i32::from(*tag),
                Item::Object(..) => 7,
                Item::New(pc) => 8 | (i32::from(*pc) << 8),
            });
        }
        let frame = self.frames.get(index as usize)?;
        Some(match category {
            FRAME_TYPE => i32::from(frame.tag),
            TARGET => frame.pc as i32,
            LOCALS => frame.locals.len() as i32,
            STACK => frame.stack.len() as i32,
            _ => return None,
        })
    }

    pub fn text(&self, category: i32, index: i32) -> Option<&str> {
        match self.item(category, index)? {
            Item::Object(name, _) => Some(name),
            _ => None,
        }
    }
}

pub(super) fn initial_locals(
    class: &ClassFile,
    method: &crate::java::classfile::Method,
    this_index: u16,
) -> Result<Vec<Item>> {
    let mut initial = Vec::new();
    if method.access & STATIC == 0 {
        initial.push(
            if method.name == "<init>" && class.name != "java/lang/Object" {
                Item::Simple(6)
            } else {
                Item::Object(class.name.as_str().into(), this_index)
            },
        );
    }
    let mut names = Vec::<Arc<str>>::new();
    let signature = Signature::parse(&method.descriptor, |name| {
        names.push(name.into());
        Ok((names.len() - 1) as u32)
    })?;
    for param in signature.params {
        initial.push(match param {
            Value::Int => Item::Simple(1),
            Value::Float => Item::Simple(2),
            Value::Double => Item::Simple(3),
            Value::Long => Item::Simple(4),
            Value::Ref(i) => Item::Object(names[i as usize].clone(), 0),
            _ => unreachable!(),
        });
    }
    Ok(initial)
}

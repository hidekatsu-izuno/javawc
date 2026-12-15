//! Linked metadata for reflection on sealed archive classes.

use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Seek},
};

use wasm_encoder::{BlockType, Instruction as W};

use super::{CLASS_ID, Layout};
use crate::wasm::bytecode::{
    exceptions::Builtin,
    language::Class,
    link::{Linker, NULL_REF},
};

#[derive(Default)]
pub(super) struct Permits {
    by_owner: BTreeMap<u32, Vec<u32>>,
}

impl Permits {
    pub(super) fn scan<R: Read + Seek>(&mut self, owner: u32, linker: &mut Linker<R>) {
        if self.by_owner.contains_key(&owner) {
            return;
        }
        if linker.classes.builtin(owner) == Some(Builtin::Language(Class::TemplateLinkage)) {
            let child = linker.builtin_instance(Builtin::Language(Class::FormatProcessor));
            self.by_owner
                .insert(owner, vec![linker.class_mirror(child).1]);
            return;
        }
        let Some(file) = linker.classes.file(owner) else {
            return;
        };
        let Some(names) = &file.permitted_subclasses else {
            return;
        };
        let interface = linker.classes.is_interface(owner);
        let mut seen = HashSet::new();
        let mut mirrors = Vec::new();
        for name in names {
            let Ok(child) = linker.classes.load(name) else {
                // The Java API omits permitted classes that cannot be loaded.
                continue;
            };
            let direct = if interface {
                linker.classes.interfaces(child).contains(&owner)
            } else {
                linker.classes.parent(child) == Some(owner)
            };
            if direct && seen.insert(child) {
                mirrors.push(linker.class_mirror(child).1);
            }
        }
        self.by_owner.insert(owner, mirrors);
    }

    pub(super) fn emit(&self, layout: Layout, code: &mut Vec<W<'static>>, dynamic: Option<u32>) {
        code.extend(Layout::field(layout.class, 0, CLASS_ID));
        code.push(W::LocalSet(1));
        if let Some(dynamic) = dynamic {
            code.extend([
                W::LocalGet(1),
                W::I32Const(crate::wasm::dynamic_class::CLASS_ID_BASE),
                W::I32GeS,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Call(dynamic),
                W::Return,
                W::End,
            ]);
        }
        for (&owner, children) in &self.by_owner {
            code.extend([
                W::LocalGet(1),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend(children.iter().copied().map(W::Call));
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: layout.classes,
                    array_size: children.len() as u32,
                },
                W::Return,
                W::End,
            ]);
        }
        code.push(W::RefNull(NULL_REF));
    }
}

//! Translate shared Class mirror identifiers to an image's layout indices.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::dynamic_class::{CLASS_ID_BASE, PROXY_MIRROR_BASE, SHARED_MIRROR_BASE};

use super::{Body, Classes};

pub(super) fn local_index<R: Read + Seek>(classes: &Classes<R>, proxy_index: Option<u32>) -> Body {
    // Interfaces have mirrors too, even though they cannot be allocated.
    let mut entries: Vec<_> = (0..classes.count())
        .filter_map(|class| Some((classes.shared_mirror_id(class)?, class as i32)))
        .collect();
    entries.sort_unstable();
    let mut code = Vec::new();
    if let Some(proxy_index) = proxy_index {
        code.extend([
            W::LocalGet(0),
            W::I32Const(PROXY_MIRROR_BASE),
            W::I32Sub,
            W::I32Const(SHARED_MIRROR_BASE - PROXY_MIRROR_BASE),
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(proxy_index),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(SHARED_MIRROR_BASE),
        W::I32Sub,
        W::I32Const(CLASS_ID_BASE - SHARED_MIRROR_BASE),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    lookup(&entries, 0, &mut code);
    code.push(W::End);
    Body::new([], code)
}

pub(super) fn archive_index<R: Read + Seek>(
    classes: &Classes<R>,
    mirror: u32,
    read_id: u32,
) -> Body {
    let mut entries: Vec<_> = (0..classes.count())
        .filter_map(|class| {
            let identity = classes.defined_identity(class)?;
            identity.archive.map(|_| (identity.id, class as i32))
        })
        .collect();
    entries.sort_unstable();
    let mut code = vec![
        W::LocalGet(0),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(mirror)),
        W::Call(read_id),
        W::LocalTee(1),
        W::If(BlockType::Empty),
    ];
    lookup(&entries, 1, &mut code);
    code.extend([W::Return, W::End]);
    super::super::documents::field(mirror, super::reflection::CLASS_ID, 0, &mut code);
    code.push(W::End);
    Body::new([ValType::I32], code)
}

fn lookup(entries: &[(i32, i32)], local: u32, code: &mut Vec<W<'static>>) {
    let Some(&(id, index)) = entries.get(entries.len() / 2) else {
        code.push(W::I32Const(i32::MAX));
        return;
    };
    if entries.len() == 1 {
        code.extend([
            W::I32Const(index),
            W::I32Const(i32::MAX),
            W::LocalGet(local),
            W::I32Const(id),
            W::I32Eq,
            W::Select,
        ]);
        return;
    }
    code.extend([
        W::LocalGet(local),
        W::I32Const(id),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    let (left, right) = entries.split_at(entries.len() / 2);
    lookup(left, local, code);
    code.push(W::Else);
    lookup(right, local, code);
    code.push(W::End);
}

pub(super) fn array_id(mirror: u32) -> Body {
    let mut code = Vec::new();
    super::super::documents::field(mirror, super::reflection::CLASS_ID, 0, &mut code);
    code.extend([
        W::LocalTee(1),
        W::I32Const(SHARED_MIRROR_BASE),
        W::I32Sub,
        W::I32Const(CLASS_ID_BASE - SHARED_MIRROR_BASE),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Add,
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I32Const(-8),
        W::I32Sub,
        W::I32Const(8),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalGet(1),
        W::I32Sub,
        W::I32Const(8),
        W::I32Shl,
        W::I32Const(SHARED_MIRROR_BASE + 1),
        W::I32Add,
        W::Return,
        W::End,
        W::I32Const(i32::MAX),
        W::End,
    ]);
    Body::new([ValType::I32], code)
}

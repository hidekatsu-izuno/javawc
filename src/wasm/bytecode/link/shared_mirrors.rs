//! Translate shared Class mirror identifiers to an image's layout indices.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::dynamic_class::{CLASS_ID_BASE, PROXY_MIRROR_BASE, SHARED_MIRROR_BASE};

use super::{Body, Classes, Linker, PAYLOAD, reflection::class_lookup::Table};

pub(super) fn local_index<R: Read + Seek>(
    linker: &mut Linker<R>,
    proxy_index: Option<u32>,
) -> anyhow::Result<Body> {
    let classes = &linker.classes;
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
    let dense = dense_indices(&entries).filter(|_| classes.loaded("[I").is_some());
    let mut locals = Vec::new();
    if let Some(words) = dense {
        let len = words.len();
        let table = Table::prepare(words, linker)?;
        locals.extend([PAYLOAD, ValType::I32]);
        // The low byte is the rank. Arrays still use their exact shared IDs.
        code.extend([
            W::LocalGet(0),
            W::I32Const(255),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::I32Const(SHARED_MIRROR_BASE),
            W::I32Sub,
            W::I32Const(8),
            W::I32ShrU,
            W::LocalTee(2),
            W::I32Const(len as i32),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(i32::MAX),
            W::Return,
            W::End,
        ]);
        table.load(1, &mut code);
        table.word(1, [W::LocalGet(2)], &mut code);
        code.extend([
            W::LocalTee(2),
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(i32::MAX),
            W::LocalGet(2),
            W::Select,
            W::Return,
            W::End,
        ]);
        entries.retain(|(id, _)| id & 255 != 0);
    }
    lookup(&entries, 0, &mut code);
    code.push(W::End);
    Ok(Body::new(locals, code))
}

// Reserve zero for holes. Budget four bytes per slot plus the lookup code,
// against at least sixteen bytes per eliminated comparison leaf.
fn dense_indices(entries: &[(i32, i32)]) -> Option<Vec<u32>> {
    let plain = entries.iter().filter(|(id, _)| id & 255 == 0);
    let &(last, _) = plain.clone().next_back()?;
    let len = ((last - SHARED_MIRROR_BASE) >> 8) as usize + 1;
    if len * 4 + 160 >= plain.clone().count() * 16 {
        return None;
    }
    let mut words = vec![0; len];
    for &(id, index) in plain {
        words[((id - SHARED_MIRROR_BASE) >> 8) as usize] = index as u32 + 1;
    }
    Some(words)
}

#[test]
fn dense_indices_skip_ranks_and_keep_zero_distinct_from_holes() {
    let base = SHARED_MIRROR_BASE;
    assert!(dense_indices(&[(base + 256, 0), (base + 65536, 1)]).is_none());
    let mut entries = vec![(base + 256, 0), (base + 257, 1), (base + 513, 2)];
    entries.extend((3..50).map(|i| (base + (i << 8), i)));
    let words = dense_indices(&entries).unwrap();
    assert_eq!(&words[..4], &[0, 1, 0, 4]);
    assert_eq!(words[49], 50);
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

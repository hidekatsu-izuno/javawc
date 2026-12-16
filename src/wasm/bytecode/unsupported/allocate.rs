//! Constructor-free allocation of JVM objects, including class initialization.
use crate::java::classfile::{ABSTRACT, INTERFACE};
use crate::wasm::{
    bytecode::{
        Body,
        documents::{field, nonnull, throw},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
    dynamic_class::{CLASS_ID_BASE, MIRROR_FLAGS, MIRROR_ID, MIRROR_NAME},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const PAGE_SIZE: u32 = 64;
const ID: u32 = 2;

// The selector is an image-local class index. A gap in the allocation set
// (e.g. an abstract class) must take the same path as a missing page.
pub(in crate::wasm::bytecode) fn page<R: Read + Seek>(l: &mut Linker<R>, owners: &[u32]) -> Body {
    let first = owners[0];
    let span = owners.last().unwrap() - first + 1;
    debug_assert!(span <= PAGE_SIZE);
    let fallback = owners.len() as u32;
    let mut labels = vec![fallback; span as usize];
    for (label, &owner) in owners.iter().enumerate() {
        labels[(owner - first) as usize] = label as u32;
    }
    let mut code = vec![W::Block(BlockType::Empty); owners.len() + 1];
    code.extend([
        W::LocalGet(0),
        W::I32Const(first as i32),
        W::I32Sub,
        W::BrTable(labels.into(), fallback),
    ]);
    for &owner in owners {
        code.extend([
            W::End,
            W::Call(l.initialize(owner)),
            l.new_object(owner),
            W::Return,
        ]);
    }
    code.extend([W::End, W::RefNull(NULL_REF), W::End]);
    Body::new([], code)
}

fn dispatch(pages: &[(u32, u32)], code: &mut Vec<W<'static>>) {
    if let [(_, function)] = pages {
        code.extend([W::LocalGet(ID), W::Call(*function)]);
        return;
    }
    let (left, right) = pages.split_at(pages.len() / 2);
    code.extend([
        W::LocalGet(ID),
        W::I32Const(right[0].0 as i32),
        W::I32LtU,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    dispatch(left, code);
    code.push(W::Else);
    dispatch(right, code);
    code.push(W::End);
}

pub(super) fn emit<R: Read + Seek>(l: &mut Linker<R>, mut c: Vec<W<'static>>) -> Result<Body> {
    const NAME: u32 = 3;
    const RESULT: u32 = 4;
    let mirror = l.classes.load_builtin(Builtin::Class);
    nonnull(1, l, &mut c);
    // Bootstrap mirrors may be shared with another image. Compare their
    // canonical references rather than image-local numeric class IDs.
    let object = l.builtin_instance(Builtin::Object);
    c.extend([
        W::LocalGet(1),
        W::Call(l.class_mirror(object).1),
        W::RefEq,
        W::If(BlockType::Empty),
        l.new_object(object),
        W::Return,
        W::End,
    ]);
    field(mirror, MIRROR_ID, 1, &mut c);
    c.extend([
        W::LocalTee(ID),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::InstantiationException, l, &mut c);
    c.push(W::End);
    field(mirror, MIRROR_NAME, 1, &mut c);
    c.extend([
        W::LocalSet(NAME),
        W::LocalGet(1),
        W::Call(l.class_mirror(mirror).1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalAccessException),
        W::LocalGet(NAME),
        &mut c,
    );
    c.push(W::End);

    // Late-defined classes belong to a separate image. Its allocator runs
    // the class initializer and registers the resulting object's class ID.
    if l.runtime_class_definition {
        field(mirror, MIRROR_FLAGS, 1, &mut c);
        c.extend([
            W::I32Const(i32::from(ABSTRACT | INTERFACE)),
            W::I32And,
            W::I32Eqz,
            W::LocalGet(ID),
            W::I32Const(CLASS_ID_BASE),
            W::I32GeS,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(l.allocate_resolved_object()),
            W::Return,
            W::End,
        ]);
    }

    // Only concrete classes can enter the allocation set. Like deserialization,
    // register each receiver for virtual dispatch without linking its constructor.
    let reflected = l.reflected_classes();
    let mut owners = Vec::new();
    for owner in 0..l.classes.count() {
        if owner == mirror
            || owner == object
            || (l.classes.file(owner).is_none() && !reflected.contains(&owner))
            || l.classes.component(owner).is_some()
            || l.classes.access(owner) & (ABSTRACT | INTERFACE) != 0
        {
            continue;
        }
        l.reflect_allocate(owner)?;
        owners.push(owner);
    }
    if !owners.is_empty() {
        // Class.ID reads are translated to local indices by the Wasm emitter
        // for shared bootstrap mirrors. Linked archives also need their own
        // class-loader identity mapping.
        if let Some(index) = l.reflection_class_index() {
            c.extend([W::LocalGet(1), W::Call(index), W::LocalSet(ID)]);
        }
        let pages: Vec<_> = owners
            .chunk_by(|a, b| a / PAGE_SIZE == b / PAGE_SIZE)
            .map(|group| (group[0], l.unsafe_allocate_page(group)))
            .collect();
        dispatch(&pages, &mut c);
        c.extend([
            W::LocalTee(RESULT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(RESULT),
            W::Return,
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(
        l.exception(Builtin::InstantiationException),
        W::LocalGet(NAME),
        &mut c,
    );
    c.push(W::End);
    Ok(Body::new([ValType::I32, PAYLOAD, PAYLOAD], c))
}

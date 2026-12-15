//! Constructor-free allocation of JVM objects, including class initialization.
use crate::java::classfile::{ABSTRACT, INTERFACE};
use crate::wasm::{
    bytecode::{
        Body,
        documents::{field, nonnull, throw},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
    dynamic_class::{CLASS_ID_BASE, MIRROR_FLAGS, MIRROR_ID, MIRROR_NAME},
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) fn emit<R: Read + Seek>(l: &mut Linker<R>, mut c: Vec<W<'static>>) -> Result<Body> {
    const ID: u32 = 2;
    const NAME: u32 = 3;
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
        c.extend([
            W::LocalGet(ID),
            W::I32Const(l.classes.mirror_id(owner)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(l.initialize(owner)),
            l.new_object(owner),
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
    Ok(Body::new([ValType::I32, PAYLOAD], c))
}

//! A local request or response has a private list of live stubs. Only an
//! index travels through ObjectOutputStream, so the implementation, filter
//! and export table never become part of the serialized graph.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    resource::{object_input, object_output},
};
use wasm_encoder::HeapType;

pub(super) const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const OUTPUT_REFS: u32 = object_output::FIELDS.len() as u32;
pub(super) const INPUT_REFS: u32 = object_input::FIELDS.len() as u32;

fn set(ty: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: ty,
        field_index,
    }
}

pub(super) fn enable_output(ty: u32, stream: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(stream),
        cast(ty),
        W::I32Const(1),
        set(ty, object_output::SUBSTITUTION_ENABLED),
    ]);
}

pub(super) fn enable_input(ty: u32, stream: u32, out: u32, output: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(stream), cast(ty)]);
    field(out, OUTPUT_REFS, output, c);
    c.extend([
        set(ty, INPUT_REFS),
        W::LocalGet(stream),
        cast(ty),
        W::I32Const(1),
        set(ty, object_input::SUBSTITUTION_ENABLED),
    ]);
}

pub(super) fn replace<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // The object stream has already applied writeReplace. A Remote that
    // has never been exported still goes through normal serialization.
    let remote = l.classes.load_builtin(builtin(Remote));
    c.push(W::LocalGet(1));
    l.type_test(remote, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    unicast::substitute(1, 2, W::LocalSet(1), l, c)?;
    invocation::handler(1, class, l, c)?;
    c.push(W::RefTestNonNull(HeapType::Concrete(
        l.classes.load_builtin(builtin(Invocation)),
    )));
    for kind in [LocalRegistry, RemoteStub] {
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(builtin(kind)))),
            W::I32Or,
        ]);
    }
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    let (list, init) = collections::constructor(class, LIST, EMPTY, l)?;
    field(class, OUTPUT_REFS, 0, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(2),
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        set(class, OUTPUT_REFS),
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::StructNew(l.builtin_instance(builtin(CallToken))),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let token = l.classes.load_builtin(builtin(CallToken));
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(token)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    field(class, INPUT_REFS, 0, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(I32)),
        W::I32Const(1),
        W::Else,
    ]);
    field(token, 0, 1, c);
    c.extend([
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::End,
        W::If(BlockType::Empty),
    ]);
    documents::throw(
        Builtin::IoException(exceptions::io::Class::InvalidObject),
        l,
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
    ]);
    Ok(vec![PAYLOAD, I32])
}

// The general ObjectInputStream lookup excludes javawc/internal classes.
// Resolve this one private descriptor only on the paired RMI stream.
pub(super) fn resolve_class<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let token = l.classes.load_builtin(builtin(CallToken));
    let name = l.classes.binary_name(token);
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            crate::wasm::bytecode::resource::serialization::DESCRIPTOR,
            "getName",
            STR,
            l,
        )?),
        W::Call(word(&name, l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::Call(l.class_mirror(token).1),
        W::Return,
        W::End,
    ]);
    object_input::graph::resolve_class(l, c)
}

// Delay registration until the whole return value has been decoded.
// Ordinary ObjectInputStream instances must not initiate network traffic.
pub(super) const ACK_NEEDED: u32 = INPUT_REFS + 1;
pub(super) fn save_reference<R: Read + Seek>(
    class: u32,
    reference: u32,
    ack: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let input = l.classes.load_builtin(builtin(NetworkInput));
    let (list, init) = collections::constructor(class, LIST, EMPTY, l)?;
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(input)),
        W::If(BlockType::Empty),
        W::LocalGet(ack),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(input),
        W::I32Const(1),
        set(input, ACK_NEEDED),
        W::End,
    ]);
    field(input, INPUT_REFS, 1, c);
    c.extend([
        W::LocalTee(tmp),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(tmp),
        W::Call(init),
        W::LocalGet(1),
        cast(input),
        W::LocalGet(tmp),
        set(input, INPUT_REFS),
        W::End,
        W::LocalGet(tmp),
        W::LocalGet(reference),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

//! Default stream field descriptors and staged class data.

pub(in crate::wasm::bytecode) mod apply;

use super::*;

const ARRAY: &str = "[Ljava/lang/Object;";
const BYTES: &str = "[B";
const LONGS: &str = "[J";
pub(super) const SLOT: Builtin = Builtin::Serialization(serialization::Class::WireValues);
pub(super) const SLOT_DESCRIPTOR: u32 = 0;
const SLOT_SUPER: u32 = 1;
pub(super) const SLOT_PRIMITIVES: u32 = 2;
pub(super) const SLOT_REFERENCES: u32 = 3;
pub(in crate::wasm::bytecode) const VALUE_FIELDS: &[ValType] = &[PAYLOAD; 4];

pub(super) const NAMES: u32 = 3;
pub(super) const KINDS: u32 = 4;
pub(super) const SUPER: u32 = 5;

pub(super) fn schema<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (count, index, names, kinds, name, kind, seen_reference, scratch, signatures) =
        (2, 3, 4, 5, 6, 7, 8, 9, 10);
    let names_array = linker.classes.load(ARRAY)?;
    let bytes = linker.classes.load(BYTES)?;
    let mut code = Vec::new();
    scalar(stream, 2, linker, &mut code)?;
    code.push(W::LocalSet(count));
    field(wire, wire_values::FLAGS, 1, &mut code);
    code.extend([
        W::I32Const(wire_values::ENUM),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
        W::LocalGet(count),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    wire_values::enum_header_error(stream, wire, 1, Some(count), scratch, linker, &mut code)?;
    code.push(W::End);
    code.extend([
        W::LocalGet(count),
        W::ArrayNewDefault(names_array),
        W::LocalSet(names),
        W::LocalGet(count),
        W::ArrayNewDefault(bytes),
        W::LocalSet(kinds),
        W::LocalGet(count),
        W::ArrayNewDefault(names_array),
        W::LocalSet(signatures),
    ]);
    loop_over(index, count, &mut code);
    scalar(stream, 1, linker, &mut code)?;
    code.push(W::LocalSet(kind));
    utf(linker, &mut code);
    code.push(W::LocalSet(name));

    is_reference(kind, &mut code);
    code.push(W::If(BlockType::Empty));
    code.extend([
        W::LocalGet(signatures),
        cast(names_array),
        W::LocalGet(index),
    ]);
    type_signature(stream, kind, scratch, linker, &mut code)?;
    code.extend([W::LocalGet(scratch), W::ArraySet(names_array), W::End]);

    is_reference(kind, &mut code);
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(seen_reference),
        W::Else,
    ]);
    width(kind, &mut code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    apply::invalid_field(
        wire,
        1,
        "invalid field type for ",
        Some(name),
        scratch,
        linker,
        &mut code,
    );
    code.extend([W::End, W::LocalGet(seen_reference), W::If(BlockType::Empty)]);
    apply::invalid_field(
        wire,
        1,
        "illegal field order",
        None,
        scratch,
        linker,
        &mut code,
    );
    code.extend([W::End, W::End]);

    code.extend([
        W::LocalGet(names),
        cast(names_array),
        W::LocalGet(index),
        W::LocalGet(name),
        W::ArraySet(names_array),
        W::LocalGet(kinds),
        cast(bytes),
        W::LocalGet(index),
        W::LocalGet(kind),
        W::ArraySet(bytes),
    ]);
    next(index, &mut code);
    put(wire, NAMES, 1, [W::LocalGet(names)], &mut code);
    put(wire, KINDS, 1, [W::LocalGet(kinds)], &mut code);
    put(wire, SIGNATURES, 1, [W::LocalGet(signatures)], &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(wire)],
            result: None,
        },
        Body::new(
            [
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

fn type_signature<R: Read + Seek>(
    stream: u32,
    kind: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(stream, FRAMING, 0, code);
    code.extend([
        W::Call(block_call(stream, "peekRaw", SINGLE, linker)?),
        W::LocalTee(kind),
        W::I32Const(TC_STRING),
        W::I32Ne,
        W::LocalGet(kind),
        W::I32Const(TC_REFERENCE),
        W::I32Ne,
        W::I32And,
        W::LocalGet(kind),
        W::I32Const(TC_LONGSTRING),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    fail(
        CORRUPTED,
        "invalid object stream field signature",
        linker,
        code,
    );
    let string = linker.runtime_string();
    code.extend([
        W::End,
        W::LocalGet(0),
        W::I32Const(METADATA_STRING),
        // A field signature is metadata and does not start a new object read.
        W::Call(linker.object_graph(Helper::ReadBody)),
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        CORRUPTED,
        "invalid object stream field signature",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(scratch),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    fail(
        CORRUPTED,
        "invalid object stream field signature",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(scratch),
        W::I32Const(0),
        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
        W::LocalSet(kind),
    ]);
    is_reference(kind, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    fail(
        CORRUPTED,
        "invalid object stream field signature",
        linker,
        code,
    );
    code.push(W::End);
    Ok(())
}

pub(super) fn validate_schema<R: Read + Seek>(
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (count, index, names, kinds) = (1, 2, 3, 4);
    let names_array = linker.classes.load(ARRAY)?;
    let bytes = linker.classes.load(BYTES)?;
    let mut code = Vec::new();
    read_schema(wire, 0, names_array, names, kinds, count, &mut code);
    loop_over(index, count, &mut code);
    code.extend([W::LocalGet(0), null()]);
    field_key(names_array, bytes, names, kinds, index, &mut code);
    code.extend([
        W::I64Const(0),
        null(),
        W::I32Const(apply::SCHEMA),
        W::Call(linker.object_graph(Helper::Apply)),
    ]);
    next(index, &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(wire)],
            result: None,
        },
        Body::new([ValType::I32, ValType::I32, PAYLOAD, PAYLOAD], code),
    ))
}

pub(super) fn read_slot<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let slot = linker.builtin_instance(SLOT);
    let (parent, names, kinds, count, index, kind, primitives, references, committed) =
        (3, 4, 5, 6, 7, 8, 9, 10, 11);
    let names_array = linker.classes.load(ARRAY)?;
    let bytes = linker.classes.load(BYTES)?;
    let longs = linker.classes.load(LONGS)?;
    let legacy = linker.classes.target_release() == 8;
    let scratch = committed + u32::from(legacy);
    let mut code = Vec::new();
    read_schema(wire, 1, names_array, names, kinds, count, &mut code);
    code.extend([
        W::LocalGet(count),
        W::I32Eqz,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(parent),
        W::Return,
        W::End,
        W::LocalGet(count),
        W::ArrayNewDefault(longs),
        W::LocalSet(primitives),
        W::LocalGet(count),
        W::ArrayNewDefault(names_array),
        W::LocalSet(references),
    ]);
    loop_over(index, count, &mut code);
    code.extend([
        W::LocalGet(kinds),
        cast(bytes),
        W::LocalGet(index),
        W::ArrayGetU(bytes),
        W::LocalSet(kind),
    ]);
    is_reference(kind, &mut code);
    code.extend([
        W::BrIf(1),
        W::LocalGet(primitives),
        cast(longs),
        W::LocalGet(index),
    ]);
    field(stream, FRAMING, 0, &mut code);
    width(kind, &mut code);
    code.extend([
        W::Call(block_call(stream, "readRawScalar", "(I)J", linker)?),
        W::ArraySet(longs),
    ]);
    next(index, &mut code);

    // Java 8 restores each class's primitive fields before reading object
    // values. Newer releases validate the entire hierarchy before writing.
    let legacy_apply = legacy.then(|| linker.object_graph(Helper::Apply));
    if let Some(apply) = legacy_apply {
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        commit_legacy(
            [names_array, bytes, longs],
            [names, kinds, primitives, references],
            committed,
            index,
            apply,
            &mut code,
        );
        code.push(W::End);
    }

    loop_over(index, count, &mut code);
    code.extend([
        W::LocalGet(references),
        cast(names_array),
        W::LocalGet(index),
        W::LocalGet(0),
    ]);
    unshared(
        wire,
        1,
        [names, names_array, index],
        scratch,
        linker,
        &mut code,
    )?;
    code.extend([
        W::Call(linker.object_graph(Helper::Read)),
        W::ArraySet(names_array),
    ]);
    next(index, &mut code);

    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ];
    if let Some(apply) = legacy_apply {
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        commit_legacy(
            [names_array, bytes, longs],
            [names, kinds, primitives, references],
            committed,
            count,
            apply,
            &mut code,
        );
        code.extend([null(), W::Return, W::End]);
        locals.push(ValType::I32);
    }
    locals.push(PAYLOAD);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(parent),
        W::LocalGet(primitives),
        W::LocalGet(references),
        W::StructNew(slot),
    ]);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![
                Value::Ref(stream),
                Value::Ref(wire),
                Value::Ref(OBJECT_TYPE),
                Value::Ref(slot),
            ],
            result: Some(Value::Ref(slot)),
        },
        Body::new(locals, code),
    ))
}

pub(super) fn unshared<R: Read + Seek>(
    wire: u32,
    descriptor: u32,
    [names, array, index]: [u32; 3],
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(wire, LOCAL_DESCRIPTOR, descriptor, code);
    code.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(scratch),
    ]);
    array_get(names, array, index, code);
    code.extend([
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getField",
            serialization::named::FIND_FIELD,
            linker,
        )?),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(scratch),
        W::Call(virtual_call(
            serialization::MEMBER,
            "isUnshared",
            "()Z",
            linker,
        )?),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn commit_legacy(
    [names_array, bytes, longs]: [u32; 3],
    [names, kinds, primitives, references]: [u32; 4],
    index: u32,
    end: u32,
    apply: u32,
    code: &mut Vec<W<'static>>,
) {
    loop_over(index, end, code);
    code.extend([W::LocalGet(1), W::LocalGet(2)]);
    field_key(names_array, bytes, names, kinds, index, code);
    array_get(primitives, longs, index, code);
    array_get(references, names_array, index, code);
    code.extend([W::I32Const(apply::LEGACY_STORE), W::Call(apply)]);
    next(index, code);
}

pub(super) fn visit<R: Read + Seek>(
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let slot = linker.builtin_instance(SLOT);
    let (descriptor, names, kinds, count, index, primes, references) = (3, 4, 5, 6, 7, 8, 9);
    let names_array = linker.classes.load(ARRAY)?;
    let bytes = linker.classes.load(BYTES)?;
    let longs = linker.classes.load(LONGS)?;
    let mut code = vec![
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ];
    field(slot, SLOT_SUPER, 0, &mut code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.object_graph(Helper::VisitValues)),
    ]);
    field(slot, SLOT_DESCRIPTOR, 0, &mut code);
    code.push(W::LocalSet(descriptor));
    field(slot, SLOT_PRIMITIVES, 0, &mut code);
    code.push(W::LocalSet(primes));
    field(slot, SLOT_REFERENCES, 0, &mut code);
    code.push(W::LocalSet(references));
    read_schema(
        wire,
        descriptor,
        names_array,
        names,
        kinds,
        count,
        &mut code,
    );
    loop_over(index, count, &mut code);
    code.extend([W::LocalGet(descriptor), W::LocalGet(1)]);
    field_key(names_array, bytes, names, kinds, index, &mut code);
    array_get(primes, longs, index, &mut code);
    array_get(references, names_array, index, &mut code);
    code.extend([W::LocalGet(2), W::Call(linker.object_graph(Helper::Apply))]);
    next(index, &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(slot), Value::Ref(OBJECT_TYPE), Value::Int],
            result: None,
        },
        Body::new(
            [
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

fn read_schema(
    wire: u32,
    descriptor: u32,
    array: u32,
    names: u32,
    kinds: u32,
    count: u32,
    code: &mut Vec<W<'static>>,
) {
    field(wire, NAMES, descriptor, code);
    code.extend([
        W::LocalTee(names),
        cast(array),
        W::ArrayLen,
        W::LocalSet(count),
    ]);
    field(wire, KINDS, descriptor, code);
    code.push(W::LocalSet(kinds));
}

fn field_key(
    names_array: u32,
    kinds_array: u32,
    names: u32,
    kinds: u32,
    index: u32,
    code: &mut Vec<W<'static>>,
) {
    array_get(names, names_array, index, code);
    code.extend([
        W::LocalGet(kinds),
        cast(kinds_array),
        W::LocalGet(index),
        W::ArrayGetU(kinds_array),
    ]);
}

pub(super) fn array_get(local: u32, array: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
    ]);
}

pub(super) fn is_reference(kind: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(kind),
        W::I32Const(i32::from(b'L')),
        W::I32Eq,
        W::LocalGet(kind),
        W::I32Const(i32::from(b'[')),
        W::I32Eq,
        W::I32Or,
    ]);
}

pub(super) fn width(kind: u32, code: &mut Vec<W<'static>>) {
    code.push(W::Block(BlockType::Result(ValType::I32)));
    for (types, length) in [(b"ZB", 1), (b"CS", 2), (b"IF", 4), (b"JD", 8)] {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(i32::from(types[0])),
            W::I32Eq,
            W::LocalGet(kind),
            W::I32Const(i32::from(types[1])),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(length),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::I32Const(0), W::End]);
}

pub(super) fn loop_over(index: u32, count: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

pub(super) fn next(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

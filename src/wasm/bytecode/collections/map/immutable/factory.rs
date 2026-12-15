//! Allocate fixed maps and snapshot input entries before probing keys.

use super::*;
use crate::wasm::bytecode::concat;

const ARRAY: &str = "[Ljava/lang/Object;";
const TYPED_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";

pub(super) fn of<R: Read + Seek>(
    size: u32,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match size {
        0 => empty(linker, code),
        1 => {
            nonnull(0, linker, code);
            nonnull(1, linker, code);
            code.extend([W::LocalGet(0), W::LocalGet(1)]);
            single(linker, code);
        }
        _ => {
            let (map, init) = constructor(caller, linker)?;
            let array = linker.classes.load(ARRAY)?;
            let params = size * 2;
            code.extend([W::StructNewDefault(map), W::LocalTee(params)]);
            code.extend((0..params).map(W::LocalGet));
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: params,
                },
                W::Call(init),
                W::LocalGet(params),
            ]);
            return Ok(vec![PAYLOAD]);
        }
    }
    Ok(vec![])
}

pub(super) fn of_entries<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 1;
    const INDEX: u32 = 2;
    const ENTRY: u32 = 3;
    const KEY: u32 = 4;
    const VALUE: u32 = 5;
    const INPUT: u32 = 6;
    const MAP: u32 = 7;

    let entries = linker.classes.load("[Ljava/util/Map$Entry;")?;
    let array = linker.classes.load(ARRAY)?;
    let get_key = virtual_method(caller, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(caller, MapEntry, "getValue", NEXT, linker)?;
    nonnull(0, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(entries),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    empty(linker, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(entries),
        W::I32Const(0),
        W::ArrayGet(entries),
        W::LocalSet(ENTRY),
    ]);
    entry_parts(ENTRY, KEY, VALUE, get_key, get_value, code);
    nonnull(KEY, linker, code);
    nonnull(VALUE, linker, code);
    code.extend([W::LocalGet(KEY), W::LocalGet(VALUE)]);
    single(linker, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Shl,
        W::ArrayNewDefault(array),
        W::LocalSet(INPUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    array_item(0, INDEX, 0, entries, code);
    code.push(W::LocalSet(ENTRY));
    entry_parts(ENTRY, KEY, VALUE, get_key, get_value, code);
    for (offset, local) in [(0, KEY), (1, VALUE)] {
        code.extend([
            W::LocalGet(INPUT),
            cast(array),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Shl,
            W::I32Const(offset),
            W::I32Add,
            W::LocalGet(local),
            W::ArraySet(array),
        ]);
    }
    let (map, init) = constructor(caller, linker)?;
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(map),
        W::LocalTee(MAP),
        W::LocalGet(INPUT),
        W::Call(init),
        W::LocalGet(MAP),
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(super) fn copy_map<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    for kind in [ImmutableMap1, ImmutableMapN] {
        let class = linker.classes.load_builtin(Builtin::Collections(kind));
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
    }
    let entries = linker.classes.load("[Ljava/util/Map$Entry;")?;
    if linker.classes.target_release() >= 21 {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_method(caller, Map, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
        ]);
        empty(linker, code);
        code.extend([W::Return, W::End]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_method(caller, Map, "entrySet", SET_VIEW, linker)?),
        W::ArrayNewFixed {
            array_type_index: entries,
            array_size: 0,
        },
        W::Call(virtual_method(caller, Set, "toArray", TYPED_ARRAY, linker)?),
        W::Call(linker.call(
            caller,
            &MethodRef {
                class: Map.name().into(),
                name: "ofEntries".into(),
                descriptor: ENTRIES_ARG.into(),
            },
            true,
        )?),
    ]);
    Ok(vec![])
}

pub(super) fn entry<R: Read + Seek>(
    copy: bool,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let holder = linker.builtin_instance(Builtin::Collections(KeyValueHolder));
    let (key, value) = if copy {
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(holder)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
        ]);
        let get_key = virtual_method(caller, MapEntry, "getKey", NEXT, linker)?;
        let get_value = virtual_method(caller, MapEntry, "getValue", NEXT, linker)?;
        entry_parts(0, 1, 2, get_key, get_value, code);
        (1, 2)
    } else {
        (0, 1)
    };
    nonnull(key, linker, code);
    nonnull(value, linker, code);
    code.extend([W::LocalGet(key), W::LocalGet(value), W::StructNew(holder)]);
    Ok(if copy { vec![PAYLOAD; 2] } else { vec![] })
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TABLE: u32 = 2;
    const LENGTH: u32 = 3;
    const INDEX: u32 = 4;
    const KEY: u32 = 5;
    const VALUE: u32 = 6;
    const POSITION: u32 = 7;

    nonnull(1, linker, code);
    let array = linker.classes.load(ARRAY)?;
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let odd = linker.exception(Builtin::InternalError);
    exceptions::throw_new_with_message(odd, W::Call(concat::word("length is odd", linker)), code);
    code.push(W::End);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32ShrU,
        set(class, COUNT),
    ]);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Shl,
        W::ArrayNewDefault(array),
        W::LocalTee(TABLE),
        set(class, BUCKETS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    array_item(1, INDEX, 0, array, code);
    code.push(W::LocalSet(KEY));
    nonnull(KEY, linker, code);
    array_item(1, INDEX, 1, array, code);
    code.push(W::LocalSet(VALUE));
    nonnull(VALUE, linker, code);
    probe(TABLE, KEY, POSITION, array, linker, code)?;
    code.extend([
        W::LocalTee(POSITION),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::Call(concat::word("duplicate key: ", linker)),
    ]);
    concat::object_string(KEY, linker, code)?;
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(VALUE)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(VALUE),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(POSITION),
        W::I32Const(-1),
        W::I32Xor,
        W::LocalSet(POSITION),
    ]);
    for (offset, local) in [(0, KEY), (1, VALUE)] {
        code.extend([
            W::LocalGet(TABLE),
            cast(array),
            W::LocalGet(POSITION),
            W::I32Const(offset),
            W::I32Add,
            W::LocalGet(local),
            W::ArraySet(array),
        ]);
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn entry_parts(
    entry: u32,
    key: u32,
    value: u32,
    get_key: u32,
    get_value: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(entry),
        W::Call(get_key),
        W::LocalSet(key),
        W::LocalGet(entry),
        W::Call(get_value),
        W::LocalSet(value),
    ]);
}

fn single<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.builtin_instance(Builtin::Collections(ImmutableMap1));
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

fn empty<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    use super::super::super::empty::{IMMUTABLE_MAP_FIELD, push_constant};
    push_constant(ImmutableMapN, IMMUTABLE_MAP_FIELD, linker, code);
}

pub(super) fn constructor<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    super::super::super::constructor(caller, Builtin::Collections(ImmutableMapN), PAIRS, linker)
}

//! ImmutableDescriptor.union preserves an existing immutable superset, including
//! the original spelling of its keys. Conflicts are checked before reuse.
use super::*;
use crate::wasm::bytecode::{collections::Class as Coll, instant::static_call};

const INPUT: u32 = 0;
const ITEM: u32 = 1;
const KEYS: u32 = 2;
const FIRST: u32 = 3;
const BEST: u32 = 4;
const MAP: u32 = 5;
const KEY: u32 = 6;
const VALUE: u32 = 7;
const OLD: u32 = 8;
const I: u32 = 9;
const J: u32 = 10;
const SIZE: u32 = 11;
const TREE: Builtin = Builtin::Collections(Coll::TreeMap);

fn next<R: Read + Seek>(
    array: u32,
    names: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Skip null elements before materializing any public field-name arrays.
    c.extend([
        W::LocalGet(INPUT),
        cast(array),
        W::LocalGet(I),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
    ]);
    increment(I, c);
    c.extend([
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(ITEM),
    ]);
    let ty = l.classes.load_builtin(IMMUTABLE_DESCRIPTOR);
    l.type_test(ty, c);
    c.push(W::If(BlockType::Result(PAYLOAD)));
    field(ty, 0, ITEM, c);
    c.extend([
        W::Else,
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            builtin(Descriptor),
            "getFieldNames",
            "()[Ljava/lang/String;",
            l,
        )?),
        W::End,
        W::LocalTee(KEYS),
        cast(names),
        W::ArrayLen,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    Ok(())
}
fn start(array: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(INPUT),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = l.classes.load("[Ljavax/management/Descriptor;")?;
    let names = l.classes.load(NAMES)?;
    let empty = l.object_constant(IMMUTABLE_DESCRIPTOR, "EMPTY_DESCRIPTOR");
    nonnull(INPUT, l, c);
    c.extend([
        W::Call(l.initialize(empty.owner)),
        W::GlobalGet(empty.index),
        W::LocalSet(BEST),
    ]);
    // A single nonempty immutable input is returned even for subclasses.
    c.push(W::Block(BlockType::Empty));
    start(input, c);
    next(input, names, l, c)?;
    c.extend([
        W::LocalGet(FIRST),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(ITEM),
    ]);
    l.type_test(class, c);
    c.extend([
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(ITEM),
        W::LocalSet(FIRST),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(FIRST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(BEST),
        W::Return,
        W::End,
        W::LocalGet(FIRST),
        W::Return,
        W::End,
    ]);
    let (tree, init) = collections::constructor(class, TREE, "(Ljava/util/Comparator;)V", l)?;
    let order = l.object_constant(Builtin::String, "CASE_INSENSITIVE_ORDER");
    c.extend([
        W::StructNewDefault(tree),
        W::LocalTee(MAP),
        W::Call(l.initialize(order.owner)),
        W::GlobalGet(order.index),
        W::Call(init),
        W::I32Const(0),
        W::LocalSet(I),
    ]);
    start(input, c);
    next(input, names, l, c)?;
    c.extend([
        W::LocalGet(KEYS),
        cast(names),
        W::ArrayLen,
        W::LocalGet(SIZE),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(ITEM),
        W::LocalSet(BEST),
        W::LocalGet(KEYS),
        cast(names),
        W::ArrayLen,
        W::LocalSet(SIZE),
        W::End,
        W::End,
        W::I32Const(0),
        W::LocalSet(J),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(J),
        W::LocalGet(KEYS),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ITEM),
        W::LocalGet(KEYS),
        cast(names),
        W::LocalGet(J),
        W::ArrayGet(names),
        W::LocalTee(KEY),
        W::Call(virtual_call(builtin(Descriptor), "getFieldValue", GET, l)?),
        W::LocalSet(VALUE),
        W::LocalGet(MAP),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            TREE,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(OLD),
    ]);
    increment(J, c);
    // As with Map.put in OpenJDK, a previous null value does not cause a conflict.
    c.extend([
        W::LocalGet(OLD),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(OLD),
        W::LocalGet(VALUE),
        W::Call(static_call(
            class,
            Builtin::Objects,
            "deepEquals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(0),
    ]);
    let stringify = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::Call(word("Inconsistent values for descriptor field ", l)),
        W::LocalGet(KEY),
        W::Call(word(": ", l)),
        W::LocalGet(OLD),
        W::Call(stringify),
        W::Call(word(" :: ", l)),
        W::LocalGet(VALUE),
        W::Call(stringify),
        W::Call(l.concatenate_strings(6)),
        W::LocalSet(OLD),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(OLD),
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SIZE),
        W::LocalGet(MAP),
        W::Call(virtual_call(TREE, "size", "()I", l)?),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BEST),
        W::Return,
        W::End,
    ]);
    let (descriptor, init) =
        collections::constructor(class, IMMUTABLE_DESCRIPTOR, "(Ljava/util/Map;)V", l)?;
    c.extend([
        W::StructNewDefault(descriptor),
        W::LocalTee(ITEM),
        W::LocalGet(MAP),
        W::Call(init),
        W::LocalGet(ITEM),
    ]);
    let mut locals = vec![PAYLOAD; 8];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}

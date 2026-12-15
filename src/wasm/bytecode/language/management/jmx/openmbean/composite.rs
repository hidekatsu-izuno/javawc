//! Composite types own two sorted maps. The description is presentation-only
//! and does not participate in equality, assignment or hashing.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    instant::static_call,
    link::NULL_REF,
};

const DESCRIPTIONS: u32 = 4;
const TYPES: u32 = 5;
const KEYS: u32 = 6;
const TREE: Builtin = Builtin::Collections(Coll::TreeMap);
const SET: Builtin = Builtin::Collections(Coll::Set);
const ITERATOR: Builtin = Builtin::Collections(Coll::Iterator);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ASSIGN: &str = "(Ljavax/management/openmbean/OpenType;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Contains,
    Type,
    Description,
    Equal,
    Value,
    Assign,
    Hash,
    Text,
}

// This method is package-private, so resolve with the actual JMX caller.
pub(super) fn assign<R: Read + Seek>(class: u32, owner: Class, l: &mut Linker<R>) -> Result<u32> {
    let target = MethodRef {
        class: builtin(owner).name().into(),
        name: "isAssignableFrom".into(),
        descriptor: ASSIGN.into(),
    };
    Ok(l.virtual_call(class, &target, false)?.0)
}
fn store(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
pub(super) fn reject(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Op::*;
    match op {
        Init => return initialize(class, l, c),
        Contains | Type | Description => {
            let contains = matches!(op, Contains);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                if contains {
                    W::I32Const(0)
                } else {
                    W::RefNull(NULL_REF)
                },
                W::Return,
                W::End,
            ]);
            field(
                class,
                if matches!(op, Description) {
                    DESCRIPTIONS
                } else {
                    TYPES
                },
                0,
                c,
            );
            let (name, desc) = if contains {
                ("containsKey", TEST)
            } else {
                ("get", GET)
            };
            c.extend([W::LocalGet(1), W::Call(virtual_call(TREE, name, desc, l)?)]);
        }
        Value => {
            let data = l.classes.load_builtin(builtin(CompositeData));
            c.push(W::LocalGet(1));
            l.type_test(data, c);
            reject(c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    builtin(CompositeData),
                    "getCompositeType",
                    "()Ljavax/management/openmbean/CompositeType;",
                    l,
                )?),
                W::Call(assign(class, CompositeType, l)?),
            ]);
        }
        Equal | Assign => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            reject(c);
            field(class, NAME, 0, c);
            field(class, NAME, 1, c);
            c.push(W::Call(l.string_equals()));
            reject(c);
            if matches!(op, Equal) {
                field(class, TYPES, 0, c);
                field(class, TYPES, 1, c);
                c.push(W::Call(virtual_call(TREE, "equals", TEST, l)?));
            } else {
                return visit(op, class, l, c);
            }
        }
        Hash | Text => return visit(op, class, l, c),
    }
    Ok(vec![])
}

fn visit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const KEY: u32 = 3;
    const ITEM: u32 = 4;
    const OUT: u32 = 5;
    const ACC: u32 = 6;
    match op {
        Op::Text => {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                W::Call(word("(name=", l)),
            ]);
            field(class, NAME, 0, c);
            c.extend([
                W::Call(word(",items=(", l)),
                W::Call(l.concatenate_strings(4)),
                W::LocalSet(OUT),
            ]);
        }
        Op::Hash => {
            field(class, NAME, 0, c);
            c.extend([
                W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                W::LocalSet(ACC),
            ]);
        }
        _ => {}
    }
    field(class, KEYS, 0, c);
    c.extend([
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    field(class, TYPES, 0, c);
    c.extend([
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(KEY),
        W::Call(virtual_call(TREE, "get", GET, l)?),
        W::LocalSet(ITEM),
    ]);
    match op {
        Op::Hash => c.extend([
            W::LocalGet(ACC),
            W::LocalGet(KEY),
            W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
            W::I32Add,
            W::LocalGet(ITEM),
            W::Call(virtual_call(builtin(OpenType), "hashCode", "()I", l)?),
            W::I32Add,
            W::LocalSet(ACC),
        ]),
        Op::Text => c.extend([
            W::LocalGet(OUT),
            W::LocalGet(ACC),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(",(itemName=", l)),
            W::Else,
            W::Call(word("(itemName=", l)),
            W::End,
            W::LocalGet(KEY),
            W::Call(word(",itemType=", l)),
            W::LocalGet(ITEM),
            W::Call(virtual_call(builtin(OpenType), "toString", TEXT, l)?),
            W::Call(word(")", l)),
            W::Call(l.concatenate_strings(6)),
            W::LocalSet(OUT),
            W::I32Const(1),
            W::LocalSet(ACC),
        ]),
        Op::Assign => {
            c.extend([
                W::LocalGet(ITEM),
                W::LocalGet(1),
                W::LocalGet(KEY),
                W::Call(virtual_call(
                    builtin(CompositeType),
                    "getType",
                    "(Ljava/lang/String;)Ljavax/management/openmbean/OpenType;",
                    l,
                )?),
                W::Call(assign(class, OpenType, l)?),
            ]);
            reject(c);
        }
        _ => unreachable!(),
    }
    c.extend([W::Br(0), W::End, W::End]);
    match op {
        Op::Text => c.extend([
            W::LocalGet(OUT),
            W::Call(word("))", l)),
            W::Call(l.concatenate_strings(2)),
        ]),
        Op::Hash => c.push(W::LocalGet(ACC)),
        _ => c.push(W::I32Const(1)),
    }
    let mut locals = vec![PAYLOAD; if matches!(op, Op::Assign) { 4 } else { 5 }];
    locals.push(ValType::I32);
    Ok(locals)
}

fn initialize<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const I: u32 = 6;
    const KEY: u32 = 7;
    const MSG: u32 = 8;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let types = l.classes.load("[Ljavax/management/openmbean/OpenType;")?;
    let (_, parent) = collections::constructor(class, builtin(OpenType), INIT, l)?;
    let illegal = l.exception(Builtin::IllegalArgumentException);
    let trim = virtual_call(Builtin::String, "trim", TEXT, l)?;
    let number = static_call(
        class,
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::LocalGet(0),
        W::Call(word("javax.management.openmbean.CompositeData", l)),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(parent),
    ]);
    for (local, ty, name, blank) in [
        (3, strings, "itemNames", false),
        (4, strings, "itemDescriptions", false),
        (5, types, "itemTypes", false),
        (3, strings, "itemNames", true),
        (4, strings, "itemDescriptions", true),
    ] {
        check_elements(class, local, ty, name, blank, l, c)?;
    }
    for (local, ty) in [(4, strings), (5, types)] {
        c.extend([
            W::LocalGet(3),
            cast(strings),
            W::ArrayLen,
            W::LocalGet(local),
            cast(ty),
            W::ArrayLen,
            W::I32Ne,
        ]);
    }
    c.extend([W::I32Or,W::If(BlockType::Empty),W::Call(word("Array arguments itemNames[], itemDescriptions[] and itemTypes[] should be of same length (got ",l))]);
    for (local, ty, sep) in [(3, strings, ", "), (4, strings, " and "), (5, types, ").")] {
        c.extend([
            W::LocalGet(local),
            cast(ty),
            W::ArrayLen,
            W::Call(number),
            W::Call(word(sep, l)),
        ]);
    }
    c.extend([W::Call(l.concatenate_strings(7)), W::LocalSet(MSG)]);
    exceptions::throw_new_with_message(illegal, W::LocalGet(MSG), c);
    c.push(W::End);
    let (tree, new) = collections::constructor(class, TREE, "()V", l)?;
    for slot in [TYPES, DESCRIPTIONS] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::StructNewDefault(tree),
            store(class, slot),
        ]);
        field(class, slot, 0, c);
        c.push(W::Call(new));
    }
    c.extend([
        W::I32Const(0),
        W::LocalSet(I),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(3),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(strings),
        W::LocalGet(I),
        W::ArrayGet(strings),
        W::Call(trim),
        W::LocalSet(KEY),
    ]);
    let put = virtual_call(
        TREE,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    for (slot, local, ty) in [(TYPES, 5, types), (DESCRIPTIONS, 4, strings)] {
        field(class, slot, 0, c);
        c.extend([
            W::LocalGet(KEY),
            W::LocalGet(local),
            cast(ty),
            W::LocalGet(I),
            W::ArrayGet(ty),
        ]);
        if slot == DESCRIPTIONS {
            c.extend([W::Call(trim), W::Call(put), W::Drop]);
        } else {
            c.extend([
                W::Call(put),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Call(word("Argument's element itemNames[", l)),
                W::LocalGet(I),
                W::Call(number),
                W::Call(word("]=\"", l)),
                W::LocalGet(3),
                cast(strings),
                W::LocalGet(I),
                W::ArrayGet(strings),
                W::Call(word("\" duplicates a previous item names.", l)),
                W::Call(l.concatenate_strings(5)),
                W::LocalSet(MSG),
            ]);
            exceptions::throw_new_with_message(
                l.exception(builtin(OpenDataException)),
                W::LocalGet(MSG),
                c,
            );
            c.push(W::End);
        }
    }
    c.extend([
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
    ]);
    field(class, TYPES, 0, c);
    c.extend([
        W::Call(virtual_call(TREE, "keySet", "()Ljava/util/Set;", l)?),
        W::Call(static_call(
            class,
            Builtin::Collections(Coll::Collections),
            "unmodifiableSet",
            "(Ljava/util/Set;)Ljava/util/Set;",
            l,
        )?),
        store(class, KEYS),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

// CompositeType and TabularType share the index and diagnostic locals.
pub(super) fn check_elements<R: Read + Seek>(
    class: u32,
    local: u32,
    ty: u32,
    name: &str,
    blank: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const I: u32 = 6;
    const MSG: u32 = 8;
    let illegal = l.exception(Builtin::IllegalArgumentException);
    let trim = virtual_call(Builtin::String, "trim", TEXT, l)?;
    let number = static_call(
        class,
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?;
    if !blank {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(local),
            cast(ty),
            W::ArrayLen,
            W::I32Eqz,
            W::End,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            illegal,
            W::Call(word(
                &format!("Argument {name}[] cannot be null or empty."),
                l,
            )),
            c,
        );
        c.push(W::End);
    }
    c.extend([
        W::I32Const(0),
        W::LocalSet(I),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(local),
        cast(ty),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(local),
        cast(ty),
        W::LocalGet(I),
        W::ArrayGet(ty),
    ]);
    let suffix = if blank {
        c.extend([
            W::Call(trim),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        ]);
        "] cannot be an empty string."
    } else {
        c.push(W::RefIsNull);
        "] cannot be null."
    };
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word(&format!("Argument's element {name}["), l)),
        W::LocalGet(I),
        W::Call(number),
        W::Call(word(suffix, l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(MSG),
    ]);
    exceptions::throw_new_with_message(illegal, W::LocalGet(MSG), c);
    c.extend([
        W::End,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

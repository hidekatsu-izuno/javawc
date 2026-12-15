//! CompositeDataSupport keeps its own sorted mapping. Item values, including
//! arrays, are shared with the caller, so hashes and text cannot be cached.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    instant::static_call,
    streams,
};
mod init;
const TREE: Builtin = Builtin::Collections(Coll::TreeMap);
const MAP: Builtin = Builtin::Collections(Coll::Map);
const SET: Builtin = Builtin::Collections(Coll::Set);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const COLLECTION: Builtin = Builtin::Collections(Coll::Collection);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const TYPE: Builtin = builtin(CompositeType);
const API: Builtin = builtin(CompositeData);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const LOOKUP: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const VALUES: &str = "()Ljava/util/Collection;";
const KEYS: &str = "()Ljava/util/Set;";
const INT: ValType = ValType::I32;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(bool),
    Get,
    Contains,
    All,
    Value,
    Values,
    Equal,
    Hash,
    Text,
}

fn keys<R: Read + Seek>(
    it: u32,
    key: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(it),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(it),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(it),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(key),
    ]);
    Ok(())
}
fn finish(c: &mut Vec<W<'static>>) {
    c.extend([W::Br(0), W::End, W::End]);
}

pub(super) fn fail<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(kind), W::Call(word(message, l)), c);
    c.push(W::End);
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Init(map) => return init::emit(map, class, l, c),
        Op::Value => {
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(TREE, "containsValue", TEST, l)?),
            ]);
        }
        Op::Values => {
            field(class, 1, 0, c);
            c.extend([
                W::Call(virtual_call(TREE, "values", VALUES, l)?),
                W::Call(static_call(
                    class,
                    Builtin::Collections(Coll::Collections),
                    "unmodifiableCollection",
                    "(Ljava/util/Collection;)Ljava/util/Collection;",
                    l,
                )?),
            ]);
        }
        Op::Get | Op::Contains => {
            let contains = matches!(op, Op::Contains);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(INT)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::String, "trim", TEXT, l)?),
            ]);
            if !contains {
                c.push(W::LocalTee(1));
            }
            c.extend([
                W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                W::End,
            ]);
            if contains {
                c.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
            } else {
                fail(
                    Builtin::IllegalArgumentException,
                    "Argument key cannot be a null or empty String.",
                    l,
                    c,
                );
            }
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(TREE, "containsKey", TEST, l)?),
            ]);
            if !contains {
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Call(word("Argument key=\"", l)),
                    W::LocalGet(1),
                    W::Call(word(
                        "\" is not an existing item name for this CompositeData instance.",
                        l,
                    )),
                    W::Call(l.concatenate_strings(3)),
                    W::LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(builtin(InvalidKeyException)),
                    W::LocalGet(1),
                    c,
                );
                c.push(W::End);
                field(class, 1, 0, c);
                c.extend([W::LocalGet(1), W::Call(virtual_call(TREE, "get", GET, l)?)]);
            }
        }
        Op::All => {
            let names = l.classes.load("[Ljava/lang/String;")?;
            let objects = l.classes.load("[Ljava/lang/Object;")?;
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(INT)),
                W::I32Const(0),
                W::Else,
                W::LocalGet(1),
                cast(names),
                W::ArrayLen,
                W::End,
                W::LocalTee(3),
                W::ArrayNewDefault(objects),
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(4),
                W::LocalGet(3),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(2),
                cast(objects),
                W::LocalGet(4),
                W::LocalGet(0),
                W::LocalGet(1),
                cast(names),
                W::LocalGet(4),
                W::ArrayGet(names),
                W::Call(virtual_call(
                    builtin(CompositeDataSupport),
                    "get",
                    LOOKUP,
                    l,
                )?),
                W::ArraySet(objects),
                W::LocalGet(4),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(4),
            ]);
            finish(c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD, INT, INT]);
        }
        _ => return visit(op, class, l, c),
    }
    Ok(vec![])
}

fn reject(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn visit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const IT: u32 = 2;
    const KEY: u32 = 3;
    const OUT: u32 = 4;
    const TEMP: u32 = 5;
    const ACC: u32 = 6;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let wrap = || W::ArrayNewFixed {
        array_type_index: array,
        array_size: 1,
    };
    match op {
        Op::Equal => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
            ]);
            let api = l.classes.load_builtin(API);
            l.type_test(api, c);
            reject(c);
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    API,
                    "getCompositeType",
                    "()Ljavax/management/openmbean/CompositeType;",
                    l,
                )?),
                W::Call(virtual_call(TYPE, "equals", TEST, l)?),
            ]);
            reject(c);
            field(class, 1, 0, c);
            c.extend([
                W::Call(virtual_call(TREE, "size", "()I", l)?),
                W::LocalGet(1),
                W::Call(virtual_call(API, "values", VALUES, l)?),
                W::Call(virtual_call(COLLECTION, "size", "()I", l)?),
                W::I32Eq,
            ]);
            reject(c);
        }
        Op::Hash => {
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(TYPE, "hashCode", "()I", l)?),
                W::LocalSet(ACC),
            ]);
        }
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
                W::Call(word("(compositeType=", l)),
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(TYPE, "toString", TEXT, l)?),
                W::Call(word(",contents={", l)),
                W::Call(l.concatenate_strings(4)),
                W::LocalSet(OUT),
            ]);
        }
        _ => unreachable!(),
    }
    field(class, 1, 0, c);
    c.push(W::Call(virtual_call(TREE, "keySet", KEYS, l)?));
    keys(IT, KEY, l, c)?;
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(TREE, "get", GET, l)?),
        wrap(),
    ]);
    match op {
        Op::Equal => {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(KEY),
                W::Call(virtual_call(API, "get", LOOKUP, l)?),
                wrap(),
                W::Call(static_call(
                    class,
                    ARRAYS,
                    "deepEquals",
                    "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
                    l,
                )?),
            ]);
            reject(c);
        }
        Op::Hash => c.extend([
            W::Call(static_call(
                class,
                ARRAYS,
                "deepHashCode",
                "([Ljava/lang/Object;)I",
                l,
            )?),
            W::I32Const(31),
            W::I32Sub,
            W::LocalGet(ACC),
            W::I32Add,
            W::LocalSet(ACC),
        ]),
        Op::Text => c.extend([
            W::Call(static_call(
                class,
                ARRAYS,
                "deepToString",
                "([Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(TEMP),
            W::LocalGet(OUT),
            W::LocalGet(ACC),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(", ", l)),
            W::Else,
            W::Call(word("", l)),
            W::End,
            W::LocalGet(KEY),
            W::Call(word("=", l)),
            W::LocalGet(TEMP),
            W::I32Const(1),
            W::LocalGet(TEMP),
            W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
            W::I32Const(1),
            W::I32Sub,
            W::Call(virtual_call(
                Builtin::String,
                "substring",
                "(II)Ljava/lang/String;",
                l,
            )?),
            W::Call(l.concatenate_strings(5)),
            W::LocalSet(OUT),
            W::I32Const(1),
            W::LocalSet(ACC),
        ]),
        _ => unreachable!(),
    }
    finish(c);
    match op {
        Op::Equal => c.push(W::I32Const(1)),
        Op::Hash => c.push(W::LocalGet(ACC)),
        _ => c.extend([
            W::LocalGet(OUT),
            W::Call(word("})", l)),
            W::Call(l.concatenate_strings(2)),
        ]),
    }
    let mut locals = vec![PAYLOAD; if matches!(op, Op::Equal) { 4 } else { 5 }];
    locals.push(INT);
    Ok(locals)
}

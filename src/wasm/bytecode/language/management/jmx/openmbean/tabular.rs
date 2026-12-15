//! TabularType preserves index order and allows repeated column names.
use super::composite::{assign, reject};
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as Coll},
    instant::static_call,
};
const ROW: u32 = 4;
const NAMES: u32 = 5;
const LIST: Builtin = Builtin::Collections(Coll::List);
const VEC: Builtin = Builtin::Collections(Coll::ArrayList);
const ROW_TYPE: Builtin = builtin(CompositeType);
const TYPE: Builtin = builtin(TabularType);
const INT: ValType = ValType::I32;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Value,
    Assign,
    Equal,
    Hash,
    Text,
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Init => return init(class, l, c),
        Op::Value => {
            let api = l.classes.load_builtin(builtin(TabularData));
            c.push(W::LocalGet(1));
            l.type_test(api, c);
            reject(c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    builtin(TabularData),
                    "getTabularType",
                    "()Ljavax/management/openmbean/TabularType;",
                    l,
                )?),
                W::Call(assign(class, TabularType, l)?),
            ]);
        }
        Op::Equal | Op::Assign => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            reject(c);
            let name = virtual_call(builtin(OpenType), "getTypeName", TEXT, l)?;
            c.extend([
                W::LocalGet(0),
                W::Call(name),
                W::LocalGet(1),
                W::Call(name),
                W::Call(l.string_equals()),
            ]);
            reject(c);
            if matches!(op, Op::Assign) {
                let names = virtual_call(TYPE, "getIndexNames", "()Ljava/util/List;", l)?;
                let row = virtual_call(
                    TYPE,
                    "getRowType",
                    "()Ljavax/management/openmbean/CompositeType;",
                    l,
                )?;
                c.extend([
                    W::LocalGet(0),
                    W::Call(names),
                    W::LocalGet(1),
                    W::Call(names),
                    W::Call(virtual_call(Builtin::Object, "equals", TEST, l)?),
                ]);
                reject(c);
                c.extend([
                    W::LocalGet(0),
                    W::Call(row),
                    W::LocalGet(1),
                    W::Call(row),
                    W::Call(assign(class, CompositeType, l)?),
                ]);
            } else {
                field(class, ROW, 0, c);
                field(class, ROW, 1, c);
                c.push(W::Call(virtual_call(ROW_TYPE, "equals", TEST, l)?));
                reject(c);
                field(class, NAMES, 0, c);
                field(class, NAMES, 1, c);
                c.push(W::Call(virtual_call(Builtin::Object, "equals", TEST, l)?));
            }
        }
        Op::Hash | Op::Text => return visit(matches!(op, Op::Text), class, l, c),
    }
    Ok(vec![])
}

fn init<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 5;
    const I: u32 = 6;
    const KEY: u32 = 7;
    const MSG: u32 = 8;
    let (_, parent) = collections::constructor(class, builtin(OpenType), INIT, l)?;
    c.extend([
        W::LocalGet(0),
        W::Call(word("javax.management.openmbean.TabularData", l)),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(parent),
        W::LocalGet(3),
        W::RefIsNull,
    ]);
    data::fail(
        Builtin::IllegalArgumentException,
        "Argument rowType cannot be null.",
        l,
        c,
    );
    let names = l.classes.load("[Ljava/lang/String;")?;
    for blank in [false, true] {
        composite::check_elements(class, 4, names, "indexNames", blank, l, c)?;
    }
    let (ty, new) = collections::constructor(class, VEC, "(I)V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(OUT),
        W::LocalGet(4),
        cast(names),
        W::ArrayLen,
        W::Call(new),
        W::I32Const(0),
        W::LocalSet(I),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(4),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        W::LocalGet(4),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalTee(KEY),
        W::Call(virtual_call(
            ROW_TYPE,
            "containsKey",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Argument's element value indexNames[", l)),
        W::LocalGet(I),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(word("]=\"", l)),
        W::LocalGet(KEY),
        W::Call(word("\" is not a valid item name for rowType.", l)),
        W::Call(l.concatenate_strings(5)),
        W::LocalSet(MSG),
    ]);
    exceptions::throw_new_with_message(
        l.exception(builtin(OpenDataException)),
        W::LocalGet(MSG),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(OUT),
        W::LocalGet(KEY),
        W::Call(virtual_call(VEC, "add", TEST, l)?),
        W::Drop,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(3),
        W::StructSet {
            struct_type_index: class,
            field_index: ROW,
        },
        W::LocalGet(0),
        cast(class),
        W::LocalGet(OUT),
        W::Call(static_call(
            class,
            Builtin::Collections(Coll::Collections),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            l,
        )?),
        W::StructSet {
            struct_type_index: class,
            field_index: NAMES,
        },
    ]);
    Ok(vec![PAYLOAD, INT, PAYLOAD, PAYLOAD])
}

fn visit<R: Read + Seek>(
    text: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const I: u32 = 2;
    const SUM: u32 = 3;
    let name = virtual_call(builtin(OpenType), "getTypeName", TEXT, l)?;
    if text {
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
            W::LocalGet(0),
            W::Call(name),
            W::Call(word(",rowType=", l)),
        ]);
        field(class, ROW, 0, c);
        c.extend([
            W::Call(virtual_call(ROW_TYPE, "toString", TEXT, l)?),
            W::Call(word(",indexNames=(", l)),
            W::Call(l.concatenate_strings(6)),
            W::LocalSet(OUT),
        ]);
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(name),
            W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
        ]);
        field(class, ROW, 0, c);
        c.extend([
            W::Call(virtual_call(ROW_TYPE, "hashCode", "()I", l)?),
            W::I32Add,
            W::LocalSet(SUM),
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
    ]);
    field(class, NAMES, 0, c);
    c.extend([
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
    ]);
    if text {
        c.extend([
            W::LocalGet(OUT),
            W::LocalGet(I),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(",", l)),
            W::Else,
            W::Call(word("", l)),
            W::End,
        ]);
    }
    field(class, NAMES, 0, c);
    c.extend([
        W::LocalGet(I),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
    ]);
    if text {
        c.extend([W::Call(l.concatenate_strings(3)), W::LocalSet(OUT)]);
    } else {
        c.extend([
            W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
            W::LocalGet(SUM),
            W::I32Add,
            W::LocalSet(SUM),
        ]);
    }
    c.extend([
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if text {
        c.extend([
            W::LocalGet(OUT),
            W::Call(word("))", l)),
            W::Call(l.concatenate_strings(2)),
        ]);
    } else {
        c.push(W::LocalGet(SUM));
    }
    Ok(vec![PAYLOAD, INT, INT])
}

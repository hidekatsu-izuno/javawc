//! Materialize the JSTL Result while the statement owns a live JDBC cursor.
//! The public ResultSupport methods turn SQLException into null. The JSP
//! action uses the internal entry point to preserve failures for c:catch.
use super::{Class, emit::cast};
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    sql,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const READ: &str = "(Ljava/sql/ResultSet;II)Ljakarta/servlet/jsp/jstl/sql/Result;";
const IMPL: Builtin = Builtin::Servlet(Class::SqlResultImpl);
const LIST: Builtin = Builtin::Collections(C::ArrayList);

pub(super) fn support<R: Read + Seek>(
    class: u32,
    limit: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let err = if limit { 2 } else { 1 };
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(0),
        W::I32Const(0),
        if limit {
            W::LocalGet(1)
        } else {
            W::I32Const(-1)
        },
        W::Call(static_call(class, IMPL, "read", READ, l)?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(err),
        W::RefTestNonNull(HeapType::Concrete(
            l.builtin_instance(Builtin::Sql(sql::Class::Exception)),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(err),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD])
}

fn columns(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(COL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COL),
        W::LocalGet(WIDTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
}
fn next_column(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(COL),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COL),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
const META: u32 = 3;
const WIDTH: u32 = 4;
const COL: u32 = 5;
const NAMES: u32 = 6;
const MAPS: u32 = 7;
const ROWS: u32 = 8;
const MAP: u32 = 9;
const ROW: u32 = 10;
const VALUE: u32 = 11;
const COUNT: u32 = 12;
const LIMITED: u32 = 13;

pub(super) fn read<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let rs = Builtin::by_name("java/sql/ResultSet").expect("JDBC ResultSet");
    let meta = Builtin::by_name("java/sql/ResultSetMetaData").expect("JDBC metadata");
    let names = l.classes.load("[Ljava/lang/String;")?;
    let row = l.classes.load("[Ljava/lang/Object;")?;
    let tree = Builtin::Collections(C::TreeMap);
    let (map, new_map) = collections::constructor(class, tree, "(Ljava/util/Comparator;)V", l)?;
    let (list, new_list) = collections::constructor(class, LIST, "()V", l)?;
    let order = l.object_constant(Builtin::String, "CASE_INSENSITIVE_ORDER");
    let next = virtual_call(rs, "next", "()Z", l)?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            rs,
            "getMetaData",
            "()Ljava/sql/ResultSetMetaData;",
            l,
        )?),
        W::LocalTee(META),
        W::Call(virtual_call(meta, "getColumnCount", "()I", l)?),
        W::LocalTee(WIDTH),
        W::ArrayNewDefault(names),
        W::LocalSet(NAMES),
    ]);
    columns(c);
    c.extend([
        W::LocalGet(NAMES),
        cast(names),
        W::LocalGet(COL),
        W::LocalGet(META),
        W::LocalGet(COL),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            meta,
            "getColumnName",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::ArraySet(names),
    ]);
    next_column(c);
    for slot in [MAPS, ROWS] {
        c.extend([
            W::StructNewDefault(list),
            W::LocalTee(slot),
            W::Call(new_list),
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(1),
        W::Br(1),
        W::End,
        // Reading one extra row distinguishes an exact fit from truncation.
        W::LocalGet(COUNT),
        W::LocalGet(2),
        W::I32Eq,
        W::LocalTee(LIMITED),
        W::BrIf(1),
        W::StructNewDefault(map),
        W::LocalTee(MAP),
        W::Call(l.initialize(order.owner)),
        W::GlobalGet(order.index),
        W::Call(new_map),
        W::LocalGet(WIDTH),
        W::ArrayNewDefault(row),
        W::LocalSet(ROW),
    ]);
    columns(c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(COL),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(rs, "getObject", "(I)Ljava/lang/Object;", l)?),
        W::LocalSet(VALUE),
        W::LocalGet(0),
        W::Call(virtual_call(rs, "wasNull", "()Z", l)?),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalSet(VALUE),
        W::End,
        W::LocalGet(ROW),
        cast(row),
        W::LocalGet(COL),
        W::LocalGet(VALUE),
        W::ArraySet(row),
        W::LocalGet(MAP),
        W::LocalGet(NAMES),
        cast(names),
        W::LocalGet(COL),
        W::ArrayGet(names),
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            tree,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    next_column(c);
    for (slot, item) in [(MAPS, MAP), (ROWS, ROW)] {
        c.extend([W::LocalGet(slot), W::LocalGet(item), W::Call(add), W::Drop]);
    }
    c.extend([
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
    ]);
    for (slot, desc) in [
        (MAPS, "[Ljava/util/SortedMap;"),
        (ROWS, "[[Ljava/lang/Object;"),
    ] {
        let array = l.classes.load(desc)?;
        c.extend([
            W::LocalGet(slot),
            W::LocalGet(COUNT),
            W::ArrayNewDefault(array),
            W::Call(virtual_call(
                LIST,
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                l,
            )?),
        ]);
    }
    c.extend([
        W::LocalGet(NAMES),
        W::LocalGet(COUNT),
        W::LocalGet(LIMITED),
        W::StructNew(l.builtin_instance(IMPL)),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

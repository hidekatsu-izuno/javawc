//! MXBean mapping of a Map<String,String> to a table indexed by "key".
use super::*;
use crate::wasm::bytecode::language::management::jmx::{
    SIMPLE_TYPE,
    openmbean::Class::{CompositeDataSupport, CompositeType, TabularDataSupport, TabularType},
};

pub(super) const MAP_TYPE: &str = "java.util.Map<java.lang.String, java.lang.String>";
const SNAPSHOT: u32 = 2;
const KEYS: u32 = 3;
const NAMES: u32 = 4;
const ROW_TYPE: u32 = 5;
const VALUES: u32 = 6;
const TABLE: u32 = 7;
const KEY: u32 = 8;
const ROW: u32 = 9;
pub(super) const LOCALS: usize = 8;

// The RuntimeMXBean snapshot is on the operand stack. Schema creation is
// outside the row loop and immutable open types can be reused across reads.
pub(super) fn table<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let map = Builtin::Collections(collections::Class::Map);
    let table = builtin(Open(TabularDataSupport));
    c.push(W::LocalSet(SNAPSHOT));
    schema(class, l, c)?;
    c.push(W::LocalSet(ROW));
    allocate(
        class,
        table,
        "(Ljavax/management/openmbean/TabularType;)V",
        &[ROW],
        TABLE,
        l,
        c,
    )?;
    c.extend([
        W::Drop,
        W::LocalGet(SNAPSHOT),
        W::Call(virtual_call(map, "keySet", "()Ljava/util/Set;", l)?),
        W::Call(virtual_call(
            SET_API,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(KEYS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(KEYS),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(TABLE),
        W::LocalGet(KEYS),
        W::Call(virtual_call(ITERATOR, "next", ITEM, l)?),
        W::LocalTee(KEY),
        W::LocalGet(SNAPSHOT),
        W::LocalGet(KEY),
        W::Call(virtual_call(map, "get", LOOKUP, l)?),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 2,
        },
        W::LocalSet(VALUES),
    ]);
    allocate(
        class,
        builtin(Open(CompositeDataSupport)),
        "(Ljavax/management/openmbean/CompositeType;[Ljava/lang/String;[Ljava/lang/Object;)V",
        &[ROW_TYPE, NAMES, VALUES],
        ROW,
        l,
        c,
    )?;
    c.extend([
        W::Call(virtual_call(
            table,
            "put",
            "(Ljavax/management/openmbean/CompositeData;)V",
            l,
        )?),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TABLE),
    ]);
    Ok(())
}

pub(super) fn schema<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let schema = l.object_constant(FACTORY, "propertyTableType").index;
    let row = l.object_constant(FACTORY, "propertyRowType").index;
    let text = l.object_constant(SIMPLE_TYPE, "STRING");
    c.extend([
        W::Call(word("key", l)),
        W::Call(word("value", l)),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 2,
        },
        W::LocalSet(NAMES),
        W::GlobalGet(schema),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word(MAP_TYPE, l)),
        W::LocalSet(KEY),
        W::Call(l.initialize(text.owner)),
        W::GlobalGet(text.index),
        W::GlobalGet(text.index),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/openmbean/OpenType;")?,
            array_size: 2,
        },
        W::LocalSet(VALUES),
    ]);
    allocate(
        class,
        builtin(Open(CompositeType)),
        "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljavax/management/openmbean/OpenType;)V",
        &[KEY, KEY, NAMES, NAMES, VALUES],
        ROW_TYPE,
        l,
        c,
    )?;
    c.extend([
        W::GlobalSet(row),
        W::Call(word("key", l)),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 1,
        },
        W::LocalSet(VALUES),
    ]);
    allocate(
        class,
        builtin(Open(TabularType)),
        "(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/CompositeType;[Ljava/lang/String;)V",
        &[KEY, KEY, ROW_TYPE, VALUES],
        ROW,
        l,
        c,
    )?;
    c.extend([
        W::GlobalSet(schema),
        W::End,
        W::GlobalGet(schema),
        W::GlobalGet(row),
        W::LocalSet(ROW_TYPE),
    ]);
    Ok(())
}

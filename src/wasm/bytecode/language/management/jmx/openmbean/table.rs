//! TabularData uses object arrays for lookups but stores immutable list keys.
//! Map overloads retain the historical casts and return values of the JMX API.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as Coll},
    instant::static_call,
    streams,
};
mod index;
mod rows;
mod value;
const TYPE: u32 = 0;
const NAMES: u32 = 1;
const CONTENTS: u32 = 2;
const SELF: Builtin = builtin(TabularDataSupport);
const API: Builtin = builtin(TabularData);
const ROW: Builtin = builtin(CompositeData);
const TABLE: Builtin = builtin(TabularType);
const MAP: Builtin = Builtin::Collections(Coll::Map);
const LIST: Builtin = Builtin::Collections(Coll::List);
const COLLECTION: Builtin = Builtin::Collections(Coll::Collection);
const HASH: Builtin = Builtin::Collections(Coll::HashMap);
const ORDERED: Builtin = Builtin::Collections(Coll::LinkedHashMap);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const INT: ValType = ValType::I32;
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const OBJECTS: &str = "[Ljava/lang/Object;";
const STRINGS: &str = "[Ljava/lang/String;";
const ROWS: &str = "[Ljavax/management/openmbean/CompositeData;";
const VALUES: &str = "()Ljava/util/Collection;";
const TYPE_DESC: &str = "()Ljavax/management/openmbean/TabularType;";
const ROW_DESC: &str = "()Ljavax/management/openmbean/CompositeType;";
const TO_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";
const HAS_ROW: &str = "(Ljavax/management/openmbean/CompositeData;)Z";
const BULK: &str = "([Ljavax/management/openmbean/CompositeData;)V";
const FIND: &str = "([Ljava/lang/Object;)Ljavax/management/openmbean/CompositeData;";
const HAS: &str = "([Ljava/lang/Object;)Z";
const SET: &str = "()Ljava/util/Set;";
const SIZE: &str = "()I";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(bool),
    Type,
    Index,
    Lookup(&'static str, bool),
    Put(bool),
    Bulk(bool),
    Delegate(&'static str, &'static str),
    ContainsValue,
    Empty,
    Clone,
    Equal,
    Hash,
    Text,
}
impl Op {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (TabularDataSupport,"<init>","(Ljavax/management/openmbean/TabularType;)V"|"(Ljavax/management/openmbean/TabularType;IF)V")=>Self::Init(descriptor.ends_with("IF)V")),
    (TabularData|TabularDataSupport,"getTabularType",TYPE_DESC)=>Self::Type,
    (TabularData|TabularDataSupport,"calculateIndex","(Ljavax/management/openmbean/CompositeData;)[Ljava/lang/Object;")=>Self::Index,
    (TabularData|TabularDataSupport,"size",SIZE)=>Self::Delegate("size",SIZE),
    (TabularData|TabularDataSupport,"isEmpty","()Z")=>Self::Empty,
    (TabularData|TabularDataSupport,"containsKey",HAS)=>Self::Lookup("containsKey",false),
    (TabularDataSupport,"containsKey",TEST)=>Self::Lookup("containsKey",true),
    (TabularData|TabularDataSupport,"containsValue",HAS_ROW)=>Self::ContainsValue,
    (TabularDataSupport,"containsValue",TEST)=>Self::ContainsValue,
    (TabularData|TabularDataSupport,"get",FIND)=>Self::Lookup("get",false),
    (TabularData|TabularDataSupport,"remove",FIND)=>Self::Lookup("remove",false),
    (TabularDataSupport,"get",GET)=>Self::Lookup("get",true),
    (TabularDataSupport,"remove",GET)=>Self::Lookup("remove",true),
    (TabularData|TabularDataSupport,"put","(Ljavax/management/openmbean/CompositeData;)V")=>Self::Put(false),
    (TabularDataSupport,"put",PUT)=>Self::Put(true),
    (TabularData|TabularDataSupport,"putAll",BULK)=>Self::Bulk(false),
    (TabularDataSupport,"putAll","(Ljava/util/Map;)V")=>Self::Bulk(true),
    (TabularData|TabularDataSupport,"clear","()V")=>Self::Delegate("clear","()V"),
    (TabularData|TabularDataSupport,"keySet",SET)=>Self::Delegate("keySet",SET),
    (TabularData|TabularDataSupport,"values",VALUES)=>Self::Delegate("values",VALUES),
    (TabularDataSupport,"entrySet",SET)=>Self::Delegate("entrySet",SET),
    (TabularDataSupport,"clone","()Ljava/lang/Object;")=>Self::Clone,
    (TabularData|TabularDataSupport,"equals",TEST)=>Self::Equal,
    (TabularData|TabularDataSupport,"hashCode",SIZE)=>Self::Hash,
    (TabularData|TabularDataSupport,"toString",TEXT)=>Self::Text,
    }
}
fn store(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
fn number<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )
}
fn as_list<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        ARRAYS,
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        l,
    )
}
fn row_type<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    field(class, TYPE, 0, c);
    c.push(W::Call(virtual_call(TABLE, "getRowType", ROW_DESC, l)?));
    Ok(())
}
fn error<R: Read + Seek>(
    kind: Class,
    count: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([W::Call(l.concatenate_strings(count)), W::LocalSet(temp)]);
    exceptions::throw_new_with_message(l.exception(builtin(kind)), W::LocalGet(temp), c);
    c.push(W::End);
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Init(full) => {
            c.extend([W::LocalGet(1), W::RefIsNull]);
            data::fail(
                Builtin::IllegalArgumentException,
                "Argument tabularType cannot be null.",
                l,
                c,
            );
            let (ty, init) =
                collections::constructor(class, ORDERED, if full { "(IF)V" } else { "()V" }, l)?;
            let temp = if full { 4 } else { 2 };
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                store(class, TYPE),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::Call(virtual_call(
                    TABLE,
                    "getIndexNames",
                    "()Ljava/util/List;",
                    l,
                )?),
                W::LocalTee(temp),
                W::LocalGet(temp),
                W::Call(virtual_call(LIST, "size", SIZE, l)?),
                W::ArrayNewDefault(l.classes.load(STRINGS)?),
                W::Call(virtual_call(LIST, "toArray", TO_ARRAY, l)?),
                store(class, NAMES),
                W::StructNewDefault(ty),
                W::LocalTee(temp),
            ]);
            if full {
                c.extend([W::LocalGet(2), W::LocalGet(3)]);
            }
            c.extend([
                W::Call(init),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(temp),
                store(class, CONTENTS),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Op::Type => field(class, TYPE, 0, c),
        Op::Delegate(name, desc) => {
            field(class, CONTENTS, 0, c);
            c.push(W::Call(virtual_call(MAP, name, desc, l)?));
        }
        Op::Empty => c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(SELF, "size", SIZE, l)?),
            W::I32Eqz,
        ]),
        Op::ContainsValue => {
            field(class, CONTENTS, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(MAP, "containsValue", TEST, l)?),
            ]);
        }
        Op::Lookup(name, map) => return index::lookup(name, map, class, l, c),
        Op::Put(_) | Op::Index | Op::Bulk(_) => return rows::emit(op, class, l, c),
        Op::Clone => {
            let (ty, new) = collections::constructor(class, HASH, "(Ljava/util/Map;)V", l)?;
            c.extend([
                W::LocalGet(0),
                W::Call(l.object_clone()),
                W::LocalTee(1),
                cast(class),
                W::StructNewDefault(ty),
                W::LocalTee(2),
            ]);
            field(class, CONTENTS, 0, c);
            c.extend([
                W::Call(new),
                W::LocalGet(2),
                store(class, CONTENTS),
                W::LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        _ => return value::emit(op, class, l, c),
    }
    Ok(vec![])
}

//! Baggage is independent of the current Span. Builders own a mutable tree;
//! each build captures an immutable, key-ordered snapshot.
use super::trace::{EXTRACT, INJECT, PUT, READ, STORE, STR, call, current_context};
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{concat::word, documents::cast, standard},
};
use collections::Class as Collection;

const TREE: Builtin = Builtin::Collections(Collection::TreeMap);
const MAP: Builtin = Builtin::Collections(Collection::Map);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const SB: Builtin = Builtin::StringBuilder;
const BAG: &str = "()Lio/opentelemetry/api/baggage/Baggage;";
const BUILDER: &str = "()Lio/opentelemetry/api/baggage/BaggageBuilder;";
const META: &str = "()Lio/opentelemetry/api/baggage/BaggageEntryMetadata;";
const PUT_PAIR: &str =
    "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/baggage/BaggageBuilder;";
const PUT_ENTRY: &str = "(Ljava/lang/String;Ljava/lang/String;Lio/opentelemetry/api/baggage/BaggageEntryMetadata;)Lio/opentelemetry/api/baggage/BaggageBuilder;";
const REMOVE: &str = "(Ljava/lang/String;)Lio/opentelemetry/api/baggage/BaggageBuilder;";
const FROM: &str = "(Lio/opentelemetry/context/Context;)Lio/opentelemetry/api/baggage/Baggage;";
const AS_MAP: &str = "()Ljava/util/Map;";
const FOR_EACH: &str = "(Ljava/util/function/BiConsumer;)V";
const ENTRY: &str = "(Ljava/lang/String;)Lio/opentelemetry/api/baggage/BaggageEntry;";
const VALUE: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const INSERT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const GET_ALL: &str = "(Ljava/lang/Object;Ljava/lang/String;)Ljava/util/Iterator;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Empty,
    Builder(bool),
    Build,
    Put(bool),
    Remove,
    Meta(bool),
    Field(u32),
    From(bool, bool),
    Store,
    Size(bool),
    Get(bool),
    ForEach,
    Equal(Class),
    Hash(Class),
    Instance,
    Fields,
    Inject,
    Extract,
    Write,
    GetAll,
    Name,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Bag, "empty", BAG) => Self::Empty,
        (Bag, "builder", BUILDER) => Self::Builder(false),
        (Bag, "current", BAG) => Self::From(true,false),
        (Bag, "fromContext" | "fromContextOrNull", FROM) => Self::From(false,name=="fromContextOrNull"),
        (Bag, "storeInContext", STORE) => Self::Store,
        (Bag, "toBuilder", BUILDER) => Self::Abstract,
        (BagImpl, "toBuilder", BUILDER) => Self::Builder(true),
        (Bag, "asMap", AS_MAP) => Self::Abstract,
        (BagImpl, "asMap", AS_MAP) => Self::Field(0),
        (Bag, "size", "()I") => Self::Abstract,
        (BagImpl, "size", "()I") => Self::Size(false),
        (Bag, "isEmpty", "()Z") => Self::Size(true),
        (Bag, "getEntryValue", VALUE) => Self::Abstract,
        (BagImpl, "getEntryValue", VALUE) => Self::Get(true),
        (Bag, "getEntry", ENTRY) => Self::Get(false),
        (Bag, "forEach", FOR_EACH) => Self::Abstract,
        (BagImpl, "forEach", FOR_EACH) => Self::ForEach,
        (BagBuilder, "build", BAG) => Self::Abstract,
        (BagBuilderImpl, "build", BAG) => Self::Build,
        (BagBuilder, "put", PUT_PAIR) => Self::Put(false),
        (BagBuilder, "put", PUT_ENTRY) => Self::Abstract,
        (BagBuilderImpl, "put", PUT_ENTRY) => Self::Put(true),
        (BagBuilder, "remove", REMOVE) => Self::Abstract,
        (BagBuilderImpl, "remove", REMOVE) => Self::Remove,
        (BagEntry, "getValue", STR) => Self::Abstract,
        (BagEntry, "getMetadata", META) => Self::Abstract,
        (BagEntryImpl, "getValue", STR) => Self::Field(0),
        (BagEntryImpl, "getMetadata", META) => Self::Field(1),
        (BagMeta, "empty", META) => Self::Meta(false),
        (BagMeta, "create", "(Ljava/lang/String;)Lio/opentelemetry/api/baggage/BaggageEntryMetadata;") => Self::Meta(true),
        (BagMeta, "getValue", STR) => Self::Abstract,
        (BagMetaImpl, "getValue", STR) => Self::Field(0),
        (BagImpl | BagMetaImpl | BagEntryImpl, "equals", EQUALS) => Self::Equal(class),
        (BagImpl | BagMetaImpl | BagEntryImpl, "hashCode", "()I") => Self::Hash(class),
        (W3cBag, "getInstance", "()Lio/opentelemetry/api/baggage/propagation/W3CBaggagePropagator;") => Self::Instance,
        (W3cBag, "fields", "()Ljava/util/Collection;") => Self::Fields,
        (W3cBag, "toString", STR) => Self::Name,
        (W3cBag, "inject", INJECT) => Self::Inject,
        (W3cBag, "extract", EXTRACT) => Self::Extract,
        (Getter, "getAll", GET_ALL) => Self::GetAll,
        (BagWriter, "accept", "(Ljava/lang/Object;Ljava/lang/Object;)V") => Self::Write,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Empty
            | Self::Builder(false)
            | Self::Meta(_)
            | Self::From(..)
            | Self::Instance => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Empty => empty(class, l, c)?,
            Self::Field(i) => field(class, i, 0, c),
            Self::Meta(create) => {
                if create {
                    c.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::StructNew(l.builtin_instance(builtin(BagMetaImpl))),
                        W::Return,
                        W::End,
                    ]);
                }
                empty_meta(l, c);
            }
            Self::Builder(copy) => {
                if copy {
                    field(class, 0, 0, c);
                    c.push(W::LocalSet(1));
                    locals.push(PAYLOAD);
                }
                tree(class, u32::from(copy) * 2, copy.then_some(1), l, c)?;
                locals.push(PAYLOAD);
                c.push(W::StructNew(l.builtin_instance(builtin(BagBuilderImpl))));
            }
            Self::Build => {
                field(class, 0, 0, c);
                c.push(W::LocalSet(1));
                tree(class, 2, Some(1), l, c)?;
                freeze(class, l, c)?;
                locals.extend([PAYLOAD; 2]);
            }
            Self::Put(false) => {
                c.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
                empty_meta(l, c);
                c.push(call(BagBuilder, "put", PUT_ENTRY, l)?);
            }
            Self::Put(true) | Self::Remove => {
                let put = matches!(self, Self::Put(true));
                for i in 1..=if put { 3 } else { 1 } {
                    c.extend([
                        W::LocalGet(i),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, c);
                c.push(W::LocalGet(1));
                if put {
                    c.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::StructNew(l.builtin_instance(builtin(BagEntryImpl))),
                        W::Call(virtual_call(MAP, "put", INSERT, l)?),
                    ]);
                } else {
                    c.push(W::Call(virtual_call(MAP, "remove", LOOKUP, l)?));
                }
                c.extend([W::Drop, W::LocalGet(0)]);
            }
            Self::From(current, nullable) => {
                if current {
                    c.push(current_context(class, l)?);
                } else {
                    c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                    if nullable {
                        c.push(W::RefNull(NULL_REF));
                    } else {
                        empty(class, l, c)?;
                    }
                    c.extend([W::Return, W::End, W::LocalGet(0)]);
                }
                key(l, c);
                c.push(call(Context, "get", GET, l)?);
                if !nullable {
                    let tmp = u32::from(!current);
                    locals.push(PAYLOAD);
                    c.extend([
                        W::LocalTee(tmp),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    empty(class, l, c)?;
                    c.extend([W::Else, W::LocalGet(tmp), W::End]);
                }
            }
            Self::Store => {
                c.push(W::LocalGet(1));
                key(l, c);
                c.extend([W::LocalGet(0), call(Context, "with", WITH, l)?]);
            }
            Self::Size(true) => c.extend([W::LocalGet(0), call(Bag, "size", "()I", l)?, W::I32Eqz]),
            Self::Size(false) => {
                field(class, 0, 0, c);
                c.push(W::Call(virtual_call(MAP, "size", "()I", l)?));
            }
            Self::Get(value) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    call(Bag, "asMap", AS_MAP, l)?,
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "get", LOOKUP, l)?),
                ]);
                if value {
                    c.extend([
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::RefNull(NULL_REF),
                        W::Else,
                        W::LocalGet(1),
                        call(BagEntry, "getValue", STR, l)?,
                        W::End,
                    ]);
                }
            }
            Self::ForEach => {
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "forEach", FOR_EACH, l)?),
                ]);
            }
            Self::Equal(k) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for i in 0..k.fields().len() as u32 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.push(W::Call(virtual_call(Builtin::Object, "equals", EQUALS, l)?));
                    if i > 0 {
                        c.push(W::I32And);
                    }
                }
            }
            Self::Hash(BagImpl | AttrsImpl) => {
                // ImmutableKeyValuePairs hashes a flat, ordered key/value array.
                field(class, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", l)?),
                    W::Call(virtual_call(
                        Builtin::Collections(Collection::Iterable),
                        "iterator",
                        "()Ljava/util/Iterator;",
                        l,
                    )?),
                    W::LocalSet(1),
                    W::I32Const(1),
                    W::LocalSet(3),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
                    W::LocalSet(2),
                ]);
                for name in ["getKey", "getValue"] {
                    c.extend([
                        W::LocalGet(3),
                        W::I32Const(31),
                        W::I32Mul,
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::Collections(Collection::MapEntry),
                            name,
                            "()Ljava/lang/Object;",
                            l,
                        )?),
                        W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
                        W::I32Add,
                        W::LocalSet(3),
                    ]);
                }
                c.extend([
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(3),
                    W::I32Const(1_000_003),
                    W::I32Xor,
                ]);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Hash(k) => {
                c.push(W::I32Const(1));
                for i in 0..k.fields().len() as u32 {
                    c.extend([W::I32Const(1_000_003), W::I32Mul]);
                    field(class, i, 0, c);
                    c.extend([
                        W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
                        W::I32Xor,
                    ]);
                }
            }
            Self::Instance => singleton(W3cBag, l, c),
            Self::Name => c.push(W::Call(word("W3CBaggagePropagator", l))),
            Self::Fields => c.extend([
                W::Call(word("baggage", l)),
                utility(
                    class,
                    "singletonList",
                    "(Ljava/lang/Object;)Ljava/util/List;",
                    l,
                )?,
            ]),
            Self::GetAll => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    call(Getter, "get", READ, l)?,
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    utility(class, "emptyIterator", "()Ljava/util/Iterator;", l)?,
                    W::Else,
                    W::LocalGet(2),
                    utility(
                        class,
                        "singletonList",
                        "(Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?,
                    W::Call(virtual_call(
                        Builtin::Collections(Collection::List),
                        "iterator",
                        "()Ljava/util/Iterator;",
                        l,
                    )?),
                    W::End,
                ]);
            }
            Self::Inject => return inject(class, l, c),
            Self::Extract => return extract(class, l, c),
            Self::Write => return write_entry(class, l, c),
        }
        Ok(locals)
    }
}

pub(super) fn utility<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(l.call(
        class,
        &MethodRef {
            class: "java/util/Collections".into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )?))
}
fn tree<R: Read + Seek>(
    class: u32,
    tmp: u32,
    source: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let desc = if source.is_some() {
        "(Ljava/util/Map;)V"
    } else {
        "()V"
    };
    let (ty, ctor) = collections::constructor(class, TREE, desc, l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(tmp)]);
    if let Some(src) = source {
        c.push(W::LocalGet(src));
    }
    c.extend([W::Call(ctor), W::LocalGet(tmp)]);
    Ok(())
}
fn freeze<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        utility(
            class,
            "unmodifiableMap",
            "(Ljava/util/Map;)Ljava/util/Map;",
            l,
        )?,
        W::StructNew(l.builtin_instance(builtin(BagImpl))),
    ]);
    Ok(())
}
fn key<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let slot = l.object_constant(builtin(Bag), "KEY").index;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("opentelemetry-baggage-key", l)),
        W::StructNew(l.builtin_instance(builtin(KeyImpl))),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
    ]);
}
fn empty_meta<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let slot = l.object_constant(builtin(BagMeta), "EMPTY").index;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("", l)),
        W::StructNew(l.builtin_instance(builtin(BagMetaImpl))),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
    ]);
}
fn empty<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let slot = l.object_constant(builtin(Bag), "EMPTY").index;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        utility(class, "emptyMap", AS_MAP, l)?,
        W::StructNew(l.builtin_instance(builtin(BagImpl))),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
    ]);
    Ok(())
}

fn inject<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for i in [1, 3] {
        c.extend([
            W::LocalGet(i),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    c.push(W::LocalGet(1));
    key(l, c);
    let (ty, ctor) = collections::constructor(class, SB, "()V", l)?;
    c.extend([
        call(Context, "get", GET, l)?,
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(5),
        W::Call(ctor),
        W::LocalGet(4),
        W::LocalGet(5),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(builtin(BagWriter))),
        call(Bag, "forEach", FOR_EACH, l)?,
        W::LocalGet(5),
        W::Call(virtual_call(SB, "length", "()I", l)?),
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(word("baggage", l)),
        W::LocalGet(5),
        W::Call(virtual_call(SB, "toString", STR, l)?),
        call(Setter, "set", PUT, l)?,
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}
fn write_entry<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    field(class, 1, 0, c);
    c.extend([
        W::I32Const(64),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    c.extend(standard::text(1, string, chars));
    c.extend([W::LocalGet(2), call(BagEntry, "getValue", STR, l)?]);
    c.extend(standard::backing(string, chars));
    c.extend([
        W::LocalGet(2),
        call(BagEntry, "getMetadata", META, l)?,
        call(BagMeta, "getValue", STR, l)?,
    ]);
    c.extend(standard::backing(string, chars));
    c.push(W::I32Const(8192));
    field(class, 0, 0, c);
    c.extend([
        W::LocalTee(3),
        W::Call(virtual_call(SB, "length", "()I", l)?),
        W::I32Sub,
    ]);
    field(class, 1, 0, c);
    c.extend([
        W::I32Eqz,
        W::I32Eqz,
        W::I32Sub,
        W::Call(l.import(Import::BaggageEncode)),
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(class, 1, 0, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::I32Const(44),
        W::Call(virtual_call(
            SB,
            "append",
            "(C)Ljava/lang/StringBuilder;",
            l,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(3),
        W::LocalGet(4),
        cast(chars),
        W::StructNew(string),
        W::Call(virtual_call(
            SB,
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            l,
        )?),
        W::Drop,
        W::LocalGet(0),
        cast(class),
    ]);
    field(class, 1, 0, c);
    c.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn extract<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    let triples = l.classes.load("[[C")?;
    let string = l.runtime_string();
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    singleton(ContextImpl, l, c);
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(word("baggage", l)),
        call(Getter, "getAll", GET_ALL, l)?,
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    // Locals 4..7 hold the iterator, map, current field and decoded triples.
    // Limits apply across all header lines, including duplicate keys.
    tree(class, 5, None, l, c)?;
    c.extend([
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(4),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(6),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::LocalTee(10),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(10),
        W::I32Const(8192),
        W::LocalGet(8),
        W::I32Sub,
        W::I32GtU,
        W::BrIf(1),
        W::LocalGet(9),
        W::I32Const(64),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(8),
        W::LocalGet(10),
        W::I32Add,
        W::LocalSet(8),
    ]);
    c.extend(standard::text(6, string, chars));
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(triples),
        W::I32Const(64),
        W::LocalGet(9),
        W::I32Sub,
        W::Call(l.import(Import::BaggageDecode)),
        W::LocalSet(7),
        W::I32Const(0),
        W::LocalSet(10),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(10),
        W::LocalGet(7),
        cast(triples),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(5),
    ]);
    for _ in 0..3 {
        c.extend([
            W::LocalGet(7),
            cast(triples),
            W::LocalGet(10),
            W::ArrayGet(triples),
            cast(chars),
            W::StructNew(string),
            W::LocalGet(10),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(10),
        ]);
    }
    c.extend([
        W::StructNew(l.builtin_instance(builtin(BagMetaImpl))),
        W::StructNew(l.builtin_instance(builtin(BagEntryImpl))),
        W::Call(virtual_call(MAP, "put", INSERT, l)?),
        W::Drop,
        W::LocalGet(9),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(9),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(8),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    key(l, c);
    c.push(W::LocalGet(5));
    freeze(class, l, c)?;
    c.push(call(Context, "with", WITH, l)?);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

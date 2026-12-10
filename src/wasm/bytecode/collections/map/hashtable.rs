//! The synchronized Dictionary and Map implementation backed by WasmGC nodes.

pub(in crate::wasm::bytecode) mod wire;

use super::*;
use crate::{
    java::classfile::SYNCHRONIZED,
    wasm::bytecode::documents::{nonnull, virtual_call},
};

const ENUMERATION: &str = "()Ljava/util/Enumeration;";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    BaseInit,
    Init(u8),
    Key(Key),
    Compute(Compute),
    Size(bool),
    Clear,
    Resize,
    PutAll,
    ContainsValue(bool),
    Enumeration(Projection),
    View(Projection),
    ViewSize,
    ViewClear,
    ViewContains(Projection),
    ViewRemove(Projection),
    Iterator(Projection),
    HasNext,
    Next(bool),
    Remove,
    EntrySet,
    EntryHash,
    ForEach(bool),
    Equals,
    Hash,
    Text,
    Clone,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Dictionary, "<init>", "()V") => Self::BaseInit,
        (Dictionary, "size", "()I") => Self::Abstract,
        (Dictionary, "isEmpty", "()Z") => Self::Abstract,
        (Dictionary, "keys" | "elements", ENUMERATION) => Self::Abstract,
        (Dictionary, "get" | "remove", GET) => Self::Abstract,
        (Dictionary, "put", PAIR) => Self::Abstract,
        (Hashtable, "<init>", "()V") => Self::Init(0),
        (Hashtable, "<init>", "(I)V") => Self::Init(1),
        (Hashtable, "<init>", "(IF)V") => Self::Init(2),
        (Hashtable, "<init>", MAP) => Self::Init(3),
        (Hashtable, "size", "()I") => Self::Size(false),
        (Hashtable, "isEmpty", "()Z") => Self::Size(true),
        (Hashtable, "containsKey", HAS) => Self::Key(Key::Contains),
        (Hashtable, "contains" | "containsValue", HAS) => Self::ContainsValue(name == "contains"),
        (Hashtable, "get", GET) => Self::Key(Key::Get),
        (Hashtable, "getOrDefault", PAIR) => Self::Key(Key::Default),
        (Hashtable, "put", PAIR) => Self::Key(Key::Put),
        (Hashtable, "putIfAbsent", PAIR) => Self::Key(Key::PutIfAbsent),
        (Hashtable, "remove", GET) => Self::Key(Key::Remove),
        (Hashtable, "remove", MATCH) => Self::Key(Key::RemoveMatch),
        (Hashtable, "replace", PAIR) => Self::Key(Key::Replace),
        (Hashtable, "replace", REPLACE) => Self::Key(Key::ReplaceMatch),
        (Hashtable, "computeIfAbsent", COMPUTE_FUNCTION) => Self::Compute(Compute::Absent),
        (Hashtable, "computeIfPresent", COMPUTE_BINARY) => Self::Compute(Compute::Present),
        (Hashtable, "compute", COMPUTE_BINARY) => Self::Compute(Compute::Always),
        (Hashtable, "merge", MERGE) => Self::Compute(Compute::Merge),
        (Hashtable, "putAll", MAP) => Self::PutAll,
        (Hashtable, "clear", "()V") => Self::Clear,
        (Hashtable, "rehash", "()V") => Self::Resize,
        (Hashtable, "clone", NEXT) => Self::Clone,
        (Hashtable, "toString", TEXT) => Self::Text,
        (Hashtable, "equals", HAS) => Self::Equals,
        (Hashtable, "hashCode", "()I") => Self::Hash,
        (Hashtable, "keySet", SET_VIEW) => Self::View(Projection::Key),
        (Hashtable, "entrySet", SET_VIEW) => Self::View(Projection::Entry),
        (Hashtable, "values", COLLECTION_VIEW) => Self::View(Projection::Value),
        (Hashtable, "keys" | "elements", ENUMERATION) => Self::Enumeration(if name == "keys" { Projection::Key } else { Projection::Value }),
        (Hashtable, "forEach", FOR_EACH) => Self::ForEach(false),
        (Hashtable, "replaceAll", REPLACE_ALL) => Self::ForEach(true),
        (HashtableKeys | HashtableValues | HashtableEntries, "size", "()I") => Self::ViewSize,
        (HashtableKeys | HashtableValues | HashtableEntries, "clear", "()V") => Self::ViewClear,
        (HashtableKeys | HashtableValues | HashtableEntries, "contains", HAS) => Self::ViewContains(Projection::from_view(class)),
        (HashtableKeys | HashtableValues | HashtableEntries, "remove", HAS) => Self::ViewRemove(Projection::from_view(class)),
        (HashtableKeys | HashtableValues | HashtableEntries, "iterator", ITERATOR) => Self::Iterator(Projection::from_view(class)),
        (HashtableEnumerator, "hasNext" | "hasMoreElements", HAS_NEXT) => Self::HasNext,
        (HashtableEnumerator, "next" | "nextElement", NEXT) => Self::Next(name == "nextElement"),
        (HashtableEnumerator, "remove", "()V") => Self::Remove,
        (HashtableEntry, "setValue", GET) => Self::EntrySet,
        (HashtableEntry, "hashCode", "()I") => Self::EntryHash,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Resize => PROTECTED,
            Self::Key(_)
            | Self::Compute(_)
            | Self::Size(_)
            | Self::Clear
            | Self::PutAll
            | Self::ContainsValue(true)
            | Self::Enumeration(_)
            | Self::ForEach(_)
            | Self::Equals
            | Self::Hash
            | Self::Text
            | Self::Clone => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn backing_monitor(self) -> Option<u32> {
        matches!(self, Self::Remove).then_some(0)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::BaseInit => vec![],
            Self::Init(kind) => initialize(class, kind, linker, &mut code)?,
            Self::Size(empty) => {
                read(class, SIZE, 0, &mut code);
                if empty {
                    code.push(W::I32Eqz);
                }
                vec![]
            }
            Self::Key(Key::Default) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Hashtable, "get", GET, linker)?),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                ]);
                vec![PAYLOAD]
            }
            Self::Key(key) => apply(class, key, Storage::Hashtable, linker, &mut code)?,
            Self::Compute(operation) => {
                compute(class, operation, Storage::Hashtable, linker, &mut code)?
            }
            Self::Clear => {
                clear(class, table::Shape::Hashtable, linker, &mut code)?;
                vec![]
            }
            Self::Resize => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.map_helper(Helper::Hashtable(TableOperation::Resize))),
                ]);
                vec![]
            }
            Self::PutAll => {
                let put = virtual_method(class, Hashtable, "put", PAIR, linker)?;
                put_mappings(class, put, linker, &mut code)?
            }
            Self::Enumeration(projection) => {
                read(class, SIZE, 0, &mut code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                let empty = static_collections(class, "emptyEnumeration", ENUMERATION, linker)?;
                code.extend([W::Call(empty), W::Return, W::End]);
                views::enumeration(projection, linker, &mut code)?
            }
            Self::View(projection) => view(class, projection, linker, &mut code),
            Self::ContainsValue(true) => contains(class, linker, &mut code)?,
            Self::ContainsValue(false) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Hashtable, "contains", HAS, linker)?),
                ]);
                vec![]
            }
            Self::ViewSize | Self::ViewClear => {
                let (name, descriptor) = if matches!(self, Self::ViewClear) {
                    ("clear", "()V")
                } else {
                    ("size", "()I")
                };
                read(class, 0, 0, &mut code);
                code.push(W::Call(virtual_method(
                    class, Hashtable, name, descriptor, linker,
                )?));
                vec![]
            }
            Self::ViewContains(projection) => views::contains(
                class,
                projection,
                Iteration::Hashtable(false),
                linker,
                &mut code,
            )?,
            Self::ViewRemove(Projection::Key) => {
                read(class, 0, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Hashtable, "remove", GET, linker)?),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                vec![]
            }
            Self::ViewRemove(projection) => views::remove(
                class,
                projection,
                Iteration::Hashtable(false),
                linker,
                &mut code,
            )?,
            Self::Iterator(projection) => views::iterator(
                class,
                projection,
                Iteration::Hashtable(false),
                linker,
                &mut code,
            )?,
            Self::HasNext => views::has_next(class, &mut code),
            Self::Next(enumerating) => {
                views::next(class, Iteration::Hashtable(enumerating), linker, &mut code)?
            }
            Self::Remove => {
                views::remove_next(class, Iteration::Hashtable(false), linker, &mut code)?
            }
            Self::EntrySet => {
                nonnull(1, linker, &mut code);
                exchange_value(class, NODE_VALUE, 0, 1, &mut code);
                vec![]
            }
            Self::EntryHash => {
                read(class, NODE_HASH, 0, &mut code);
                read(class, NODE_VALUE, 0, &mut code);
                code.push(W::LocalSet(1));
                raw_hash(1, linker, &mut code)?;
                code.push(W::I32Xor);
                vec![PAYLOAD]
            }
            Self::ForEach(replace) => traverse(class, replace, linker, &mut code)?,
            Self::Equals => views::map_equals(class, linker, &mut code)?,
            Self::Hash => hash(class, linker, &mut code)?,
            Self::Text => defaults::as_string(class, linker, &mut code)?,
            Self::Clone => clone_map(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn static_collections<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Collections.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

pub(super) fn object_equals<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Object, "equals", HAS, linker)
}

pub(super) fn check_arguments<R: Read + Seek>(
    op: Key,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if matches!(
        op,
        Key::Put | Key::PutIfAbsent | Key::Replace | Key::RemoveMatch | Key::ReplaceMatch
    ) {
        nonnull(2, linker, code);
    }
    if op == Key::ReplaceMatch {
        nonnull(3, linker, code);
    }
    nonnull(1, linker, code);
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    kind: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(kind, 1 | 2) {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
    }
    if kind == 2 {
        code.extend([
            W::LocalGet(2),
            W::F32Const(0.0.into()),
            W::F32Gt,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
    }
    receiver(class, 0, code);
    code.extend([
        if kind == 2 {
            W::LocalGet(2)
        } else {
            W::F32Const(DEFAULT_LOAD.into())
        },
        set(class, LOAD_FACTOR),
    ]);
    receiver(class, 0, code);
    match kind {
        1 | 2 => code.extend([
            W::LocalGet(1),
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(1),
            W::End,
        ]),
        3 => {
            let size = virtual_method(class, Map, "size", "()I", linker)?;
            code.extend([
                W::LocalGet(1),
                W::Call(size),
                W::I32Const(2),
                W::I32Mul,
                W::LocalTee(2),
                W::I32Const(11),
                W::I32LtU,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(11),
                W::Else,
                W::LocalGet(2),
                W::End,
            ]);
        }
        _ => code.push(W::I32Const(11)),
    }
    code.extend([
        set(class, THRESHOLD),
        W::LocalGet(0),
        W::Call(linker.map_helper(Helper::Hashtable(TableOperation::Resize))),
    ]);
    if kind == 3 {
        let put_all = virtual_method(class, Hashtable, "putAll", MAP, linker)?;
        code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(put_all)]);
        Ok(vec![ValType::I32])
    } else {
        Ok(vec![])
    }
}

fn view<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let delegate = match projection {
        Projection::Key => HashtableKeys,
        Projection::Value => HashtableValues,
        Projection::Entry => HashtableEntries,
    };
    let delegate = linker.builtin_instance(Builtin::Collections(delegate));
    let wrapper = synchronized::wrapper(projection != Projection::Value, linker);
    let field = projection.field();
    read(class, field, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    receiver(class, 0, code);
    code.extend([
        W::LocalGet(0),
        W::StructNew(delegate),
        W::LocalGet(0),
        W::StructNew(wrapper),
        W::LocalTee(1),
        set(class, field),
        W::End,
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}

fn contains<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    views::new_iterator(
        0,
        2,
        3,
        Projection::Value,
        Iteration::Hashtable(true),
        linker,
        code,
    )?;
    let has_next = virtual_method(class, Enumeration, "hasMoreElements", HAS_NEXT, linker)?;
    let next = virtual_method(class, Enumeration, "nextElement", NEXT, linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(next),
        W::LocalGet(1),
        W::Call(object_equals(linker)?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn traverse<R: Read + Seek>(
    class: u32,
    replace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, owner, descriptor) = if replace {
        ("apply", "java/util/function/BiFunction", PAIR)
    } else {
        (
            "accept",
            "java/util/function/BiConsumer",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
        )
    };
    let callback = linker
        .virtual_call(
            class,
            &MethodRef {
                class: owner.into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            true,
        )?
        .0;
    nonnull(1, linker, code);
    read(class, MOD_COUNT, 0, code);
    code.push(W::LocalSet(5));
    let has_next = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let node = linker
        .classes
        .load_builtin(Builtin::Collections(HashtableEntry));
    views::new_iterator(
        0,
        2,
        3,
        Projection::Entry,
        Iteration::Hashtable(false),
        linker,
        code,
    )?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(next),
        W::LocalSet(4),
        W::LocalGet(1),
    ]);
    read(node, NODE_KEY, 4, code);
    read(node, NODE_VALUE, 4, code);
    code.push(W::Call(callback));
    if replace {
        code.push(W::LocalSet(6));
        nonnull(6, linker, code);
        receiver(node, 4, code);
        code.extend([W::LocalGet(6), set(node, NODE_VALUE)]);
    }
    read(class, MOD_COUNT, 0, code);
    code.extend([W::LocalGet(5), W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.extend([W::End, W::Br(0), W::End, W::End]);
    Ok([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
        .into_iter()
        .chain(replace.then_some(PAYLOAD))
        .collect())
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let flag = |code: &mut Vec<_>| {
        receiver(class, 0, code);
        read(class, LOAD_FACTOR, 0, code);
        code.extend([W::F32Neg, set(class, LOAD_FACTOR)]);
    };
    read(class, LOAD_FACTOR, 0, code);
    code.extend([
        W::F32Const(0.0.into()),
        W::F32Lt,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
    ]);
    flag(code);
    exceptions::open_catch(code);
    let mut locals = views::map_hash(class, linker, code)?;
    code.extend([W::LocalSet(3), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(4));
    flag(code);
    code.extend([W::LocalGet(4), W::Throw(exceptions::TAG), W::End]);
    flag(code);
    code.push(W::LocalGet(3));
    locals.extend([ValType::I32, PAYLOAD]);
    Ok(locals)
}

fn clone_map<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = table::Shape::Hashtable.array(linker)?;
    let node = linker.builtin_instance(Builtin::Collections(HashtableEntry));
    let (copy, original, buckets, index, current, previous, fresh) = (1, 2, 3, 4, 5, 6, 7);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_clone()),
        W::LocalSet(copy),
    ]);
    for field in [KEYS, VALUES, ENTRIES] {
        receiver(class, copy, code);
        code.extend([W::RefNull(NULL_REF), set(class, field)]);
    }
    receiver(class, copy, code);
    code.extend([W::I32Const(0), set(class, MOD_COUNT)]);
    read(class, TABLE, 0, code);
    code.extend([
        W::LocalTee(original),
        cast(array),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalSet(buckets),
    ]);
    receiver(class, copy, code);
    code.extend([
        W::LocalGet(buckets),
        set(class, TABLE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.push(W::LocalGet(index));
    receiver(array, original, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    receiver(array, original, code);
    code.extend([
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(current),
        W::RefNull(NULL_REF),
        W::LocalSet(previous),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    for field in [NODE_HASH, NODE_KEY, NODE_VALUE] {
        read(node, field, current, code);
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::StructNew(node),
        W::LocalSet(fresh),
        W::LocalGet(previous),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    receiver(array, buckets, code);
    code.extend([
        W::LocalGet(index),
        W::LocalGet(fresh),
        W::ArraySet(array),
        W::Else,
    ]);
    receiver(node, previous, code);
    code.extend([
        W::LocalGet(fresh),
        set(node, NODE_NEXT),
        W::End,
        W::LocalGet(fresh),
        W::LocalSet(previous),
    ]);
    read(node, NODE_NEXT, current, code);
    code.extend([
        W::LocalSet(current),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(copy),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

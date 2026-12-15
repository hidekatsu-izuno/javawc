//! Compact WasmGC maps created by java.util factory methods.

mod factory;
mod view;
mod wire;

use super::*;
use crate::{
    java::classfile::VARARGS,
    wasm::bytecode::documents::{nonnull, virtual_call},
};

const ENTRY_PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map$Entry;";
const PAIR_MAP: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;";
const ENTRIES_ARG: &str = "([Ljava/util/Map$Entry;)Ljava/util/Map;";
const COPY_MAP: &str = "(Ljava/util/Map;)Ljava/util/Map;";
const COPY_ENTRY: &str = "(Ljava/util/Map$Entry;)Ljava/util/Map$Entry;";
const PAIRS: &str = "([Ljava/lang/Object;)V";
const FACTORIES: &[&str] = &[
    "()Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
];

const KEY: u32 = 0;
const VALUE: u32 = 1;
const BUCKETS: u32 = 0;
const COUNT: u32 = 1;
const KEY_VIEW: u32 = 2;
const VALUE_VIEW: u32 = 3;
const ENTRY_VIEW: u32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Of(u32),
    OfEntries,
    CopyMap,
    Entry(bool),
    Singleton,
    Init,
    Replace,
    Resolve,
    Lookup(Key, Class),
    ContainsValue(Class),
    Hash(Class),
    Cardinality(Class, bool),
    View(Class, Projection),
    VisitSingle,
    RemoveSingle,
    PutAllSingle,
    Reject,
    ViewMethod(view::Method),
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Map, "ofEntries", ENTRIES_ARG) => Self::OfEntries,
        (Map, "copyOf", COPY_MAP) => Self::CopyMap,
        (Map, "entry", ENTRY_PAIR) => Self::Entry(false),
        (MapEntry, "copyOf", COPY_ENTRY) => Self::Entry(true),
        (Collections, "singletonMap", PAIR_MAP) => Self::Singleton,
        (ImmutableMap1 | ImmutableMapN, "writeReplace", NEXT) => Self::Replace,
        (CollSer, "readResolve", NEXT) => Self::Resolve,
        (ImmutableMapN, "<init>", PAIRS) => Self::Init,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "get", GET) => Self::Lookup(Key::Get, class),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "getOrDefault", PAIR) => Self::Lookup(Key::Default, class),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "containsKey", HAS) => Self::Lookup(Key::Contains, class),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "containsValue", HAS) => Self::ContainsValue(class),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "hashCode", "()I") => Self::Hash(class),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "size", "()I") => Self::Cardinality(class, false),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "isEmpty", "()Z") => Self::Cardinality(class, true),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "keySet", SET_VIEW) => Self::View(class, Projection::Key),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "values", COLLECTION_VIEW) => Self::View(class, Projection::Value),
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "entrySet", SET_VIEW) => Self::View(class, Projection::Entry),
        (ImmutableMap1 | SingletonMap, "forEach", FOR_EACH) => Self::VisitSingle,
        (SingletonMap, "remove", GET) => Self::RemoveSingle,
        (SingletonMap, "putAll", MAP) => Self::PutAllSingle,
        (ImmutableMap1 | ImmutableMapN, "remove", GET) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN, "putAll", MAP) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "clear", "()V") => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "put" | "putIfAbsent" | "replace", PAIR) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "remove", MATCH) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "replace", REPLACE) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "replaceAll", REPLACE_ALL) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "computeIfAbsent", COMPUTE_FUNCTION) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "computeIfPresent" | "compute", COMPUTE_BINARY) => Self::Reject,
        (ImmutableMap1 | ImmutableMapN | SingletonMap, "merge", MERGE) => Self::Reject,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if class == Map && name == "of" {
            return FACTORIES
                .iter()
                .position(|&sig| sig == descriptor)
                .map(|size| Self::Of(size as u32));
        }
        Self::operation(class, name, descriptor)
            .or_else(|| view::Method::operation(class, name, descriptor).map(Self::ViewMethod))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(view::Method::operation_signatures(class))
            .chain(
                (class == Map)
                    .then_some(FACTORIES.iter().map(|&sig| ("of", sig)))
                    .into_iter()
                    .flatten(),
            )
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::OfEntries => PUBLIC | STATIC | VARARGS,
            Self::Of(_) | Self::Entry(_) | Self::CopyMap | Self::Singleton => PUBLIC | STATIC,
            Self::Replace | Self::Resolve => crate::java::classfile::PRIVATE,
            Self::Init => 0,
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Of(_) | Self::OfEntries | Self::Entry(false) => 9,
            Self::CopyMap => 10,
            Self::Entry(true) => 17,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Of(size) => factory::of(size, class, linker, &mut code)?,
            Self::OfEntries => factory::of_entries(class, linker, &mut code)?,
            Self::CopyMap => factory::copy_map(class, linker, &mut code)?,
            Self::Entry(copy) => factory::entry(copy, class, linker, &mut code)?,
            Self::Singleton => {
                let map = linker.builtin_instance(Builtin::Collections(SingletonMap));
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                code.extend((0..3).map(|_| W::RefNull(NULL_REF)));
                code.push(W::StructNew(map));
                vec![]
            }
            Self::Replace => wire::replace(class, linker, &mut code)?,
            Self::Resolve => wire::resolve(class, linker, &mut code)?,
            Self::Init => factory::initialize(class, linker, &mut code)?,
            Self::Lookup(operation, kind) => lookup(class, kind, operation, linker, &mut code)?,
            Self::ContainsValue(kind) => contains_value(class, kind, linker, &mut code)?,
            Self::Hash(kind) => hash_code(class, kind, linker, &mut code)?,
            Self::Cardinality(kind, empty) => {
                if kind == ImmutableMapN {
                    read(class, COUNT, 0, &mut code);
                    if empty {
                        code.push(W::I32Eqz);
                    }
                } else {
                    code.push(W::I32Const(i32::from(!empty)));
                }
                vec![]
            }
            Self::View(kind, projection) => {
                view::create(class, kind, projection, linker, &mut code)?
            }
            Self::ViewMethod(method) => return method.emit(class, linker, code),
            Self::VisitSingle => {
                nonnull(1, linker, &mut code);
                let sam = crate::wasm::bytecode::sam::Sam::by_name("java/util/function/BiConsumer")
                    .expect("BiConsumer");
                let accept = virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)?;
                code.push(W::LocalGet(1));
                read(class, KEY, 0, &mut code);
                read(class, VALUE, 0, &mut code);
                code.push(W::Call(accept));
                vec![]
            }
            Self::RemoveSingle => {
                query_single(class, KEY, true, linker, &mut code)?;
                when_reject(linker, &mut code);
                code.push(W::RefNull(NULL_REF));
                vec![]
            }
            Self::PutAllSingle => {
                nonnull(1, linker, &mut code);
                view::map_iterator(class, 1, linker, &mut code)?;
                let has_next = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
                let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
                code.extend([
                    W::LocalTee(2),
                    W::Call(has_next),
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(next),
                    W::LocalSet(2),
                ]);
                for accessor in ["getKey", "getValue"] {
                    let access = virtual_method(class, MapEntry, accessor, NEXT, linker)?;
                    code.extend([W::LocalGet(2), W::Call(access), W::Drop]);
                }
                reject(linker, &mut code);
                code.push(W::End);
                vec![PAYLOAD]
            }
            Self::Reject => {
                reject(linker, &mut code);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn query_single<R: Read + Seek>(
    class: u32,
    field: u32,
    accepts_null: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if accepts_null {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        read(class, field, 0, code);
        code.extend([W::RefIsNull, W::Else]);
    } else {
        nonnull(1, linker, code);
    }
    let equals = virtual_call(Builtin::Object, "equals", HAS, linker)?;
    code.push(W::LocalGet(1));
    read(class, field, 0, code);
    code.push(W::Call(equals));
    if accepts_null {
        code.push(W::End);
    }
    Ok(())
}

fn lookup<R: Read + Seek>(
    class: u32,
    kind: Class,
    action: Key,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let missing = match action {
        Key::Contains => W::I32Const(0),
        Key::Default => W::LocalGet(2),
        _ => W::RefNull(NULL_REF),
    };
    if kind != ImmutableMapN {
        query_single(class, KEY, kind == SingletonMap, linker, code)?;
        if action != Key::Contains {
            code.push(W::If(BlockType::Result(PAYLOAD)));
            read(class, VALUE, 0, code);
            code.extend([W::Else, missing, W::End]);
        }
        return Ok(vec![]);
    }
    let table = if action == Key::Default { 3 } else { 2 };
    let position = table + 1;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    nonnull(1, linker, code);
    read(class, COUNT, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        missing.clone(),
        W::Return,
        W::End,
    ]);
    read(class, BUCKETS, 0, code);
    code.push(W::LocalSet(table));
    probe(table, 1, position, array, linker, code)?;
    if action == Key::Contains {
        code.extend([W::I32Const(0), W::I32GeS]);
    } else {
        code.extend([
            W::LocalTee(position),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(PAYLOAD)),
            missing,
            W::Else,
        ]);
        array_item(table, position, 1, array, code);
        code.push(W::End);
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn contains_value<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if kind != ImmutableMapN {
        query_single(class, VALUE, kind == SingletonMap, linker, code)?;
        return Ok(vec![]);
    }
    const TABLE: u32 = 2;
    const INDEX: u32 = 3;
    const FOUND: u32 = 4;
    nonnull(1, linker, code);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let equals = virtual_call(Builtin::Object, "equals", HAS, linker)?;
    read(class, COUNT, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    read(class, BUCKETS, 0, code);
    code.extend([
        W::LocalSet(TABLE),
        W::I32Const(1),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(TABLE),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    array_item(TABLE, INDEX, 0, array, code);
    code.extend([
        W::LocalTee(FOUND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(FOUND),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn hash_code<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let hash = if kind == SingletonMap {
        linker.call(
            class,
            &MethodRef {
                class: Builtin::Objects.name().into(),
                name: "hashCode".into(),
                descriptor: "(Ljava/lang/Object;)I".into(),
            },
            false,
        )?
    } else {
        virtual_call(Builtin::Object, "hashCode", "()I", linker)?
    };
    if kind != ImmutableMapN {
        read(class, KEY, 0, code);
        code.push(W::Call(hash));
        read(class, VALUE, 0, code);
        code.extend([W::Call(hash), W::I32Xor]);
        return Ok(vec![]);
    }

    const TABLE: u32 = 1;
    const INDEX: u32 = 2;
    const HASH: u32 = 3;
    const FOUND_KEY: u32 = 4;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    read(class, COUNT, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    read(class, BUCKETS, 0, code);
    code.extend([
        W::LocalSet(TABLE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(TABLE),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    array_item(TABLE, INDEX, 0, array, code);
    code.extend([
        W::LocalTee(FOUND_KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(HASH),
        W::LocalGet(FOUND_KEY),
        W::Call(hash),
    ]);
    array_item(TABLE, INDEX, 1, array, code);
    code.extend([
        W::Call(hash),
        W::I32Xor,
        W::I32Add,
        W::LocalSet(HASH),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HASH),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

// Probe returns the occupied index, or the bitwise complement of an empty index.
fn probe<R: Read + Seek>(
    table: u32,
    key: u32,
    index: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let capacity = index + 1;
    let candidate = index + 2;
    let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
    let equals = virtual_call(Builtin::Object, "equals", HAS, linker)?;
    code.extend([
        W::LocalGet(key),
        W::Call(hash),
        W::LocalGet(table),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(capacity),
        W::I32RemS,
        W::LocalTee(index),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(capacity),
        W::I32Add,
        W::LocalSet(index),
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Shl,
        W::LocalSet(index),
        W::Block(BlockType::Result(ValType::I32)),
        W::Loop(BlockType::Empty),
    ]);
    array_item(table, index, 0, array, code);
    code.extend([
        W::LocalTee(candidate),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(-1),
        W::I32Xor,
        W::Br(2),
        W::End,
        W::LocalGet(key),
        W::LocalGet(candidate),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::Br(2),
        W::End,
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(table),
        cast(array),
        W::ArrayLen,
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(index),
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
        W::End,
    ]);
    Ok(())
}

fn array_item(table: u32, index: u32, offset: i32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(table), cast(array), W::LocalGet(index)]);
    if offset != 0 {
        code.extend([W::I32Const(offset), W::I32Add]);
    }
    code.push(W::ArrayGet(array));
}

fn when_reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    reject(linker, code);
    code.push(W::End);
}

fn reject<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
}

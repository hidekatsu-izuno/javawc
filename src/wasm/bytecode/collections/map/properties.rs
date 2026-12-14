//! Java Properties with a defaults chain and release-specific map storage.

mod text;
mod xml;
pub(in crate::wasm::bytecode) use text::prepared_load;

use super::*;
use crate::wasm::bytecode::collections::constructor;
use crate::{
    java::classfile::{SYNCHRONIZED, VOLATILE},
    wasm::bytecode::{concat, documents::virtual_call},
};

pub(in crate::wasm::bytecode) const DEFAULTS: u32 = 8;
const CONCURRENT_MAP: u32 = 9;
const GET_PROPERTY: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const GET_DEFAULT: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const SET_PROPERTY: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;";
const ENUMERATION: &str = "()Ljava/util/Enumeration;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool, bool),
    Get(bool),
    Set,
    Load(bool),
    Store(bool),
    LoadXml,
    StoreXml(xml::Encoding),
    Save,
    Names(bool),
    List(bool),
    Concurrent(&'static str, &'static str, u16),
    ConcurrentView(Projection),
    ConcurrentClone,
    ConcurrentRehash,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Properties, "<init>", "()V") => Self::Init(false, false),
        (Properties, "<init>", "(Ljava/util/Properties;)V") => Self::Init(true, false),
        (Properties, "<init>", "(I)V") => Self::Init(false, true),
        (Properties, "getProperty", GET_PROPERTY) => Self::Get(false),
        (Properties, "getProperty", GET_DEFAULT) => Self::Get(true),
        (Properties, "setProperty", SET_PROPERTY) => Self::Set,
        (Properties, "load", "(Ljava/io/Reader;)V") => Self::Load(true),
        (Properties, "load", "(Ljava/io/InputStream;)V") => Self::Load(false),
        (Properties, "loadFromXML", "(Ljava/io/InputStream;)V") => Self::LoadXml,
        (Properties, "storeToXML", "(Ljava/io/OutputStream;Ljava/lang/String;)V") => Self::StoreXml(xml::Encoding::Default),
        (Properties, "storeToXML", "(Ljava/io/OutputStream;Ljava/lang/String;Ljava/lang/String;)V") => Self::StoreXml(xml::Encoding::Name),
        (Properties, "storeToXML", "(Ljava/io/OutputStream;Ljava/lang/String;Ljava/nio/charset/Charset;)V") => Self::StoreXml(xml::Encoding::Charset),
        (Properties, "store", "(Ljava/io/Writer;Ljava/lang/String;)V") => Self::Store(true),
        (Properties, "store", "(Ljava/io/OutputStream;Ljava/lang/String;)V") => Self::Store(false),
        (Properties, "save", "(Ljava/io/OutputStream;Ljava/lang/String;)V") => Self::Save,
        (Properties, "propertyNames", ENUMERATION) => Self::Names(false),
        (Properties, "stringPropertyNames", SET_VIEW) => Self::Names(true),
        (Properties, "list", "(Ljava/io/PrintStream;)V") => Self::List(false),
        (Properties, "list", "(Ljava/io/PrintWriter;)V") => Self::List(true),
        (Properties, "keySet", SET_VIEW) => Self::ConcurrentView(Projection::Key),
        (Properties, "values", COLLECTION_VIEW) => Self::ConcurrentView(Projection::Value),
        (Properties, "entrySet", SET_VIEW) => Self::ConcurrentView(Projection::Entry),
        (Properties, "rehash", "()V") => Self::ConcurrentRehash,
        (Properties, "clone", NEXT) => Self::ConcurrentClone,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if class != Properties {
            return None;
        }
        Self::operation(class, name, descriptor).or_else(|| {
            Self::modern_methods().find_map(|(method, signature, access)| {
                (name == method && descriptor == signature)
                    .then_some(Self::Concurrent(method, signature, access))
            })
        })
    }

    fn modern_methods() -> impl std::iter::Iterator<Item = (&'static str, &'static str, u16)> {
        hashtable::Method::operation_signatures(Hashtable).filter_map(|(name, descriptor)| {
            if name.starts_with('<') || Self::operation(Properties, name, descriptor).is_some() {
                return None;
            }
            let mut access = hashtable::Method::operation(Hashtable, name, descriptor)?.access();
            if matches!(
                name,
                "size"
                    | "isEmpty"
                    | "keys"
                    | "elements"
                    | "contains"
                    | "containsKey"
                    | "get"
                    | "getOrDefault"
            ) {
                access &= !SYNCHRONIZED;
            }
            Some((name, descriptor, access))
        })
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(
            (class == Properties)
                .then(Self::modern_methods)
                .into_iter()
                .flatten()
                .map(|(name, descriptor, _)| (name, descriptor)),
        )
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Init(_, true)
            | Self::Concurrent(..)
            | Self::ConcurrentView(_)
            | Self::ConcurrentClone
            | Self::ConcurrentRehash => 9,
            Self::StoreXml(xml::Encoding::Charset) => 10,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Load(_) | Self::LoadXml | Self::Set | Self::ConcurrentClone => {
                PUBLIC | SYNCHRONIZED
            }
            Self::ConcurrentRehash => PROTECTED,
            Self::Concurrent(_, _, access) => access,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(defaults, capacity) => {
                initialize(class, defaults, capacity, linker, &mut code)?
            }
            Self::Get(false) => get_property(class, linker, &mut code)?,
            Self::Get(true) => {
                let get = virtual_method(class, Properties, "getProperty", GET_PROPERTY, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(get),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(2),
                    W::Else,
                    W::LocalGet(3),
                    W::End,
                ]);
                vec![PAYLOAD]
            }
            Self::Set => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_method(class, Hashtable, "put", PAIR, linker)?),
                ]);
                vec![]
            }
            Self::Load(characters) => text::load(class, characters, linker, &mut code)?,
            Self::Store(characters) => text::store(class, characters, linker, &mut code)?,
            Self::LoadXml => xml::load(class, linker, &mut code)?,
            Self::StoreXml(encoding) => xml::store(class, encoding, linker, &mut code)?,
            Self::Save => text::save(class, linker, &mut code)?,
            Self::Names(strings) => names(class, strings, linker, &mut code)?,
            Self::List(writer) => list(class, writer, linker, &mut code)?,
            Self::Concurrent(name, descriptor, _) => {
                read(class, CONCURRENT_MAP, 0, &mut code);
                let count = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class,
                    ConcurrentHashMap,
                    name,
                    descriptor,
                    linker,
                )?));
                vec![]
            }
            Self::ConcurrentView(projection) => {
                concurrent_view(class, projection, linker, &mut code)?;
                vec![]
            }
            Self::ConcurrentClone => {
                let (map, init) =
                    constructor(class, Builtin::Collections(ConcurrentHashMap), MAP, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_clone()),
                    W::LocalSet(1),
                ]);
                receiver(class, 1, &mut code);
                code.extend([W::StructNewDefault(map), W::LocalTee(2)]);
                read(class, CONCURRENT_MAP, 0, &mut code);
                code.extend([
                    W::Call(init),
                    W::LocalGet(2),
                    set(class, CONCURRENT_MAP),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD; 2]
            }
            Self::ConcurrentRehash => vec![],
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn defaults_field_access(release: u16) -> u16 {
    PROTECTED | if release >= 11 { VOLATILE } else { 0 }
}

fn initialize<R: Read + Seek>(
    class: u32,
    defaults: bool,
    capacity: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if defaults {
        receiver(class, 0, code);
        code.extend([W::LocalGet(1), set(class, DEFAULTS)]);
    }
    if linker.classes.target_release() < 11 {
        return hashtable::initialize(class, 0, linker, code);
    }
    let (map, init) = constructor(
        class,
        Builtin::Collections(ConcurrentHashMap),
        "(I)V",
        linker,
    )?;
    let local = if defaults || capacity { 2 } else { 1 };
    receiver(class, 0, code);
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(local),
        if capacity {
            W::LocalGet(1)
        } else {
            W::I32Const(8)
        },
        W::Call(init),
        W::LocalGet(local),
        set(class, CONCURRENT_MAP),
    ]);
    Ok(vec![PAYLOAD])
}

fn get_property<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let getter = if linker.classes.target_release() >= 11 {
        read(class, CONCURRENT_MAP, 0, code);
        virtual_method(class, ConcurrentHashMap, "get", GET, linker)?
    } else {
        code.push(W::LocalGet(0));
        linker
            .special_call(
                class,
                &MethodRef {
                    class: Hashtable.name().into(),
                    name: "get".into(),
                    descriptor: GET.into(),
                },
                false,
            )?
            .0
    };
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(1),
        W::Call(getter),
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    read(class, DEFAULTS, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_method(
            class,
            Properties,
            "getProperty",
            GET_PROPERTY,
            linker,
        )?),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn concurrent_view<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, CONCURRENT_MAP, 0, code);
    let (name, descriptor) = projection.ordinary_view();
    code.push(W::Call(virtual_method(
        class, Map, name, descriptor, linker,
    )?));
    if projection == Projection::Entry {
        code.push(W::StructNew(
            linker.builtin_instance(Builtin::Collections(PropertiesEntries)),
        ));
    }
    code.extend([
        W::LocalGet(0),
        W::StructNew(synchronized::wrapper(
            projection != Projection::Value,
            linker,
        )),
    ]);
    Ok(())
}

fn names<R: Read + Seek>(
    class: u32,
    strings: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locals = merged(class, strings, 1, linker, code)?;
    code.push(W::LocalGet(3));
    if strings {
        code.extend([
            W::Call(virtual_method(class, Map, "keySet", SET_VIEW, linker)?),
            W::Call(hashtable::static_collections(
                class,
                "unmodifiableSet",
                "(Ljava/util/Set;)Ljava/util/Set;",
                linker,
            )?),
        ]);
    } else {
        code.push(W::Call(virtual_method(
            class,
            Hashtable,
            "keys",
            ENUMERATION,
            linker,
        )?));
    }
    Ok(locals)
}

fn list<R: Read + Seek>(
    class: u32,
    writer: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let print = virtual_call(
        if writer {
            Builtin::Writer(crate::wasm::bytecode::writers::Class::PrintWriter)
        } else {
            Builtin::PrintStream
        },
        "println",
        "(Ljava/lang/String;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(concat::word("-- listing properties --", linker)),
        W::Call(print),
    ]);
    let mut locals = merged(class, false, 2, linker, code)?;
    let table = 4;
    let enumeration = 8;
    let key = 9;
    let value = 10;
    let string = linker.runtime_string();
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let more = virtual_method(class, Enumeration, "hasMoreElements", HAS_NEXT, linker)?;
    let next = virtual_method(class, Enumeration, "nextElement", NEXT, linker)?;
    code.extend([
        W::LocalGet(table),
        W::Call(virtual_method(
            class,
            Hashtable,
            "keys",
            ENUMERATION,
            linker,
        )?),
        W::LocalSet(enumeration),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(enumeration),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(enumeration),
        W::Call(next),
        W::LocalSet(key),
        W::LocalGet(table),
        W::LocalGet(key),
        W::Call(virtual_method(class, Map, "get", GET, linker)?),
        W::LocalTee(value),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.extend([
        W::End,
        W::LocalGet(value),
        W::Call(length),
        W::I32Const(40),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::I32Const(0),
        W::I32Const(37),
        W::Call(substring),
        W::Call(concat::word("...", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(value),
        W::End,
        W::LocalGet(1),
        W::LocalGet(key),
        W::Call(concat::word("=", linker)),
        W::LocalGet(value),
        W::Call(linker.concatenate_strings(3)),
        W::Call(print),
        W::Br(0),
        W::End,
        W::End,
    ]);
    locals.extend([PAYLOAD; 3]);
    Ok(locals)
}

fn merged<R: Read + Seek>(
    class: u32,
    strings: bool,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (stack, current, table, cursor, key, value) =
        (first, first + 1, first + 2, first + 3, first + 4, first + 5);
    let map_kind = if strings { HashMap } else { Hashtable };
    let (map, map_init) = constructor(class, Builtin::Collections(map_kind), "()V", linker)?;
    let (deque, deque_init) = constructor(class, Builtin::Collections(ArrayDeque), "()V", linker)?;
    let push = virtual_method(class, Deque, "push", "(Ljava/lang/Object;)V", linker)?;
    let pop = virtual_method(class, Deque, "pop", NEXT, linker)?;
    let empty = virtual_method(class, Collection, "isEmpty", "()Z", linker)?;
    let entries = virtual_method(class, Map, "entrySet", SET_VIEW, linker)?;
    let iterator = virtual_method(class, Set, "iterator", ITERATOR, linker)?;
    let more = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let get_key = virtual_method(class, MapEntry, "getKey", NEXT, linker)?;
    let get_value = virtual_method(class, MapEntry, "getValue", NEXT, linker)?;
    let put = virtual_method(class, Map, "put", PAIR, linker)?;
    let string = linker.runtime_string();
    code.extend([
        W::StructNewDefault(deque),
        W::LocalTee(stack),
        W::Call(deque_init),
        W::LocalGet(0),
        W::LocalTee(cursor),
        W::LocalSet(current),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(stack),
        W::LocalGet(current),
        W::Call(push),
    ]);
    read(class, DEFAULTS, current, code);
    code.push(W::LocalSet(current));
    // Advance the second cursor twice to detect a cyclic defaults chain.
    for _ in 0..2 {
        code.extend([
            W::LocalGet(cursor),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        read(class, DEFAULTS, cursor, code);
        code.extend([W::LocalSet(cursor), W::End]);
    }
    code.extend([
        W::LocalGet(current),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(current),
        W::LocalGet(cursor),
        W::RefEq,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::StackOverflowError),
    ));
    code.push(W::End);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(map),
        W::LocalTee(table),
        W::Call(map_init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(stack),
        W::Call(empty),
        W::BrIf(1),
        W::LocalGet(stack),
        W::Call(pop),
        W::Call(entries),
        W::Call(iterator),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(next),
        W::LocalTee(current),
        W::Call(get_key),
        W::LocalTee(key),
        W::RefTestNonNull(HeapType::Concrete(string)),
    ]);
    if strings {
        code.extend([W::I32Eqz, W::BrIf(0)]);
    } else {
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.push(W::End);
    }
    code.extend([W::LocalGet(current), W::Call(get_value), W::LocalSet(value)]);
    if strings {
        code.extend([
            W::LocalGet(value),
            W::RefTestNonNull(HeapType::Concrete(string)),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::LocalGet(table),
        W::LocalGet(key),
        W::LocalGet(value),
        W::Call(put),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD; 6])
}

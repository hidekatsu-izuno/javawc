//! Resource delegation for Java-defined class loaders.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, collections, concat,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        instant::static_call,
        link::{Linker, NULL_REF},
        streams,
    },
};

use super::{
    APPLICATION, APPLICATION_LOCAL, LOADER_PARENT, LOADER_SCOPE, Lookup, PLATFORM, PLATFORM_LOCAL,
    SYSTEM, SYSTEM_LOCAL, SYSTEM_UNNAMED, indexed_url, lookup,
};

const LOADER: Builtin = Builtin::ClassLoader;
const ENUMERATION: Builtin = Builtin::Collections(collections::Class::Enumeration);
const RESOURCE_FLAGS: i32 = 0x100 | 0x400; // NONNULL | IMMUTABLE
const URL_RESULT: &str = "(Ljava/lang/String;)Ljava/net/URL;";
const URLS_RESULT: &str = "(Ljava/lang/String;)Ljava/util/Enumeration;";
const GET: &str = "()Ljava/lang/Object;";
const TEST: &str = "()Z";

pub(super) fn get<R: Read + Seek>(
    lookup: Lookup,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 1;
    const SCOPE: u32 = 2;
    const PARENT: u32 = 3;

    nonnull(0, linker, code);
    nonnull(NAME, linker, code);
    field(class, LOADER_SCOPE, 0, code);
    code.extend([W::LocalTee(SCOPE), W::If(BlockType::Empty)]);
    archive_lookup(lookup, NAME, SCOPE, linker, code);
    code.extend([W::Return, W::End]);

    if lookup == Lookup::Stream {
        let get = virtual_call(LOADER, "getResource", URL_RESULT, linker)?;
        code.extend([W::LocalGet(0), W::LocalGet(NAME), W::Call(get)]);
        open_url(PARENT, Builtin::IOException, linker, code)?;
        return Ok(vec![ValType::I32, PAYLOAD]);
    }

    let (get, find, descriptor) = match lookup {
        Lookup::Url => ("getResource", "findResource", URL_RESULT),
        Lookup::All => ("getResources", "findResources", URLS_RESULT),
        Lookup::Stream => unreachable!("stream lookup has its own path"),
    };
    // Layer loaders search their own modules first. For a single URL,
    // a local match must not invoke user code in the parent loader.
    let local_first = linker.classes.builtin(class) == Some(Builtin::LayerClassLoader);
    let local = [
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::Call(virtual_call(LOADER, find, descriptor, linker)?),
    ];
    let return_match = [
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PARENT),
        W::Return,
        W::End,
    ];
    if local_first {
        code.extend(local.clone());
        if lookup == Lookup::Url {
            code.extend(return_match.clone());
        }
    }
    field(class, LOADER_PARENT, 0, code);
    code.extend([
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::LocalSet(SCOPE),
    ]);
    archive_lookup(lookup, NAME, SCOPE, linker, code);
    code.push(W::Else);
    code.extend([
        W::LocalGet(PARENT),
        W::LocalGet(NAME),
        W::Call(virtual_call(LOADER, get, descriptor, linker)?),
        W::End,
    ]);
    if !local_first {
        if lookup == Lookup::Url {
            code.extend(return_match);
        }
        code.extend(local);
    }
    if lookup == Lookup::All {
        let enumeration = linker.builtin_instance(Builtin::Collections(
            collections::Class::CompoundEnumeration,
        ));
        code.push(W::StructNew(enumeration));
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn find<R: Read + Seek>(
    lookup: Lookup,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, LOADER_SCOPE, 0, code);
    code.extend([W::LocalTee(2), W::If(BlockType::Empty)]);
    for (loader, local) in [
        (SYSTEM, SYSTEM_LOCAL),
        (APPLICATION, APPLICATION_LOCAL),
        (PLATFORM, PLATFORM_LOCAL),
    ] {
        code.extend([
            W::LocalGet(2),
            W::I32Const(i32::from(loader)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(i32::from(local)),
            W::LocalSet(2),
            W::End,
        ]);
    }
    archive_lookup(lookup, 1, 2, linker, code);
    code.extend([W::Return, W::End]);
    if lookup == Lookup::All {
        let empty = linker.call(
            class,
            &MethodRef {
                class: collections::Class::Collections.name().into(),
                name: "emptyEnumeration".into(),
                descriptor: "()Ljava/util/Enumeration;".into(),
            },
            false,
        )?;
        code.push(W::Call(empty));
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    Ok(vec![ValType::I32])
}

pub(super) fn find_in_module<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCOPE: u32 = 3;
    const ENTRY: u32 = 4;
    field(class, LOADER_SCOPE, 0, code);
    code.push(W::LocalSet(SCOPE));
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if !linker.classes.archive_modules().is_empty() {
        code.extend([
            W::LocalGet(SCOPE),
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(SCOPE),
        W::I32Const(i32::from(PLATFORM)),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(SCOPE),
        W::I32Const(i32::from(SYSTEM)),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(i32::from(SYSTEM_UNNAMED)),
        W::LocalSet(SCOPE),
    ]);
    archive_lookup(Lookup::Url, 2, SCOPE, linker, code);
    code.extend([W::Return, W::End]);
    let find = virtual_call(LOADER, "findResource", URL_RESULT, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(find),
        W::Return,
        W::End,
    ]);

    let modules: Vec<_> = linker
        .classes
        .boot_module_names()
        .filter_map(|name| {
            let scope = super::super::platform::module_named(linker.classes.target_release(), name)
                .map_or(linker.application_loader(), |module| module.loader);
            (scope != 0).then(|| (name.to_owned(), scope))
        })
        .collect();
    if !modules.is_empty() {
        let equals = linker.string_equals();
        let entry = linker.module_resource_entry();
        for (name, scope) in modules {
            code.extend([
                W::LocalGet(SCOPE),
                W::I32Const(i32::from(scope)),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(concat::word(&name, linker)),
                W::Call(equals),
                W::If(BlockType::Empty),
                W::I32Const(linker.classes.module_id(&name)),
                W::LocalGet(2),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::Call(entry),
                W::LocalTee(ENTRY),
                W::I32Const(0),
                W::I32GeS,
                W::If(BlockType::Empty),
                W::LocalGet(ENTRY),
            ]);
            indexed_url(linker, code);
            code.extend([W::Return, W::End, W::End, W::End]);
        }
    }
    code.push(W::RefNull(NULL_REF));
    Ok(vec![ValType::I32; 2])
}

pub(super) fn stream<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    let supplier =
        linker.builtin_instance(Builtin::Collections(collections::Class::ResourceSupplier));
    let stream = static_call(
        class,
        Builtin::Streams(streams::Class::StreamSupport),
        "stream",
        streams::SUPPLIED_STREAM,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(supplier),
        W::I32Const(RESOURCE_FLAGS),
        W::I32Const(0),
        W::Call(stream),
    ]);
    Ok(Vec::new())
}

fn archive_lookup<R: Read + Seek>(
    lookup: Lookup,
    name: u32,
    scope: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(name),
        W::RefNull(NULL_REF),
        W::LocalGet(scope),
        W::I32Const(0),
        W::Call(linker.resources(lookup)),
    ]);
}

pub(super) fn class_resource<R: Read + Seek>(
    lookup: Lookup,
    class: u32,
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, lookup::DEFINING_LOADER, 0, code);
    code.extend([
        W::LocalTee(loader),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.push(W::LocalGet(loader));
    resource_name(Some(class), linker, code)?;
    let (name, descriptor) = match lookup {
        Lookup::Url => ("getResource", URL_RESULT),
        Lookup::Stream => (
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
        ),
        Lookup::All => unreachable!("Class resource operation"),
    };
    code.extend([
        W::Call(virtual_call(LOADER, name, descriptor, linker)?),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    field(class, lookup::PACKAGE_PREFIX, 0, code);
    field(class, 0, 0, code);
    if linker.classes.target_release() == 8 {
        // Only bootstrap classes fall back to getSystemResource on Java 8.
        // Archive mirrors carry their loader scope even without a loader object.
        code.push(W::I32Const(i32::from(SYSTEM)));
        field(class, 0, 0, code);
        code.push(W::Select);
    }
    code.extend([W::I32Const(1), W::Call(linker.resources(lookup))]);
    Ok(())
}

pub(super) fn unnamed_module_resource<R: Read + Seek>(
    module: u32,
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(
        module,
        crate::wasm::bytecode::language::module::LOADER,
        0,
        code,
    );
    code.extend([
        W::LocalTee(loader),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend([W::LocalGet(loader), W::RefNull(NULL_REF)]);
    resource_name(None, linker, code)?;
    code.push(W::Call(virtual_call(
        LOADER,
        "findResource",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/net/URL;",
        linker,
    )?));
    open_url(loader, Builtin::SecurityException, linker, code)
}

// Use the same normalization as Class before the built-in loader applies
// namespace aliases. No custom loader or URL dispatch is needed here.
pub(in crate::wasm::bytecode) fn builtin_class_stream<R: Read + Seek>(
    mirror: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    nonnull(1, linker, &mut code);
    resource_name(Some(mirror), linker, &mut code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(i32::from(SYSTEM)),
        W::I32Const(0),
        W::Call(linker.resources(Lookup::Stream)),
        W::End,
    ]);
    Ok(Body::new([], code))
}

pub(super) fn resource_name<R: Read + Seek>(
    mirror: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::Call(concat::word("/", linker)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Else,
    ]);
    if let Some(class) = mirror {
        field(class, lookup::PACKAGE_PREFIX, 0, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::Else,
        ]);
        field(class, lookup::PACKAGE_PREFIX, 0, code);
        code.extend([
            W::LocalGet(1),
            W::Call(linker.concatenate_strings(2)),
            W::End,
        ]);
    } else {
        code.push(W::LocalGet(1));
    }
    code.push(W::End);
    Ok(())
}

pub(super) fn package_prefix<R: Read + Seek>(
    binary_name: u32,
    last_dot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let find = virtual_call(Builtin::String, "lastIndexOf", "(I)I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(binary_name),
        W::I32Const(i32::from(b'.')),
        W::Call(find),
        W::LocalTee(last_dot),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(binary_name),
        W::I32Const(0),
        W::LocalGet(last_dot),
        W::I32Const(1),
        W::I32Add,
        W::Call(substring),
        W::I32Const(i32::from(b'.')),
        W::I32Const(i32::from(b'/')),
        W::Call(replace),
        W::End,
    ]);
    Ok(())
}

pub(super) fn package_name<R: Read + Seek>(
    binary_name: u32,
    last_dot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(last_dot),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("", linker)),
        W::Else,
        W::LocalGet(binary_name),
        W::I32Const(0),
        W::LocalGet(last_dot),
        W::Call(substring),
    ]);
    if linker.classes.target_release() >= 9 {
        code.push(W::Call(virtual_call(
            Builtin::String,
            "intern",
            "()Ljava/lang/String;",
            linker,
        )?));
    }
    code.push(W::End);
    Ok(())
}

pub(super) fn open_url<R: Read + Seek>(
    url: u32,
    ignored: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalTee(url),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    exceptions::open_catch(code);
    let open = virtual_call(
        Builtin::Url,
        "openStream",
        "()Ljava/io/InputStream;",
        linker,
    )?;
    code.extend([W::LocalGet(url), W::Call(open), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(url));
    let error = linker.classes.load_builtin(ignored);
    linker.type_test(error, code);
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(url),
        W::Throw(TAG),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn enumeration<R: Read + Seek>(
    class: u32,
    next: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const CURRENT: u32 = 1;
    let has_more = virtual_call(ENUMERATION, "hasMoreElements", TEST, linker)?;
    let next_element = next
        .then(|| virtual_call(ENUMERATION, "nextElement", GET, linker))
        .transpose()?;
    for slot in [0, 1] {
        field(class, slot, 0, &mut code);
        code.extend([
            W::LocalTee(CURRENT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(CURRENT),
            W::Call(has_more),
            W::If(BlockType::Empty),
        ]);
        if let Some(next_element) = next_element {
            code.extend([W::LocalGet(CURRENT), W::Call(next_element)]);
        } else {
            code.push(W::I32Const(1));
        }
        code.extend([W::Return, W::End, W::End]);
        code.extend(write_field(class, slot, W::RefNull(NULL_REF)));
    }
    if next {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
    } else {
        code.push(W::I32Const(0));
    }
    code.push(W::End);
    Ok(Body::new([PAYLOAD], code))
}

pub(in crate::wasm::bytecode) fn supply<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const VALUE: u32 = 1;
    let get = virtual_call(LOADER, "getResources", URLS_RESULT, linker)?;
    let iterator = virtual_call(ENUMERATION, "asIterator", "()Ljava/util/Iterator;", linker)?;
    let split = static_call(
        class,
        Builtin::Collections(collections::Class::Spliterators),
        "spliteratorUnknownSize",
        "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(&mut code);
    field(class, 0, 0, &mut code);
    field(class, 1, 0, &mut code);
    code.extend([
        W::Call(get),
        W::Call(iterator),
        W::I32Const(RESOURCE_FLAGS),
        W::Call(split),
        W::LocalSet(VALUE),
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    code.push(W::LocalTee(VALUE));
    let io = linker.classes.load_builtin(Builtin::IOException);
    linker.type_test(io, &mut code);
    code.push(W::If(BlockType::Empty));
    let wrapped = linker.exception(Builtin::UncheckedIOException);
    exceptions::wrap_cause(wrapped, VALUE, linker, &mut code)?;
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(VALUE),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend([W::LocalGet(VALUE), W::End]);
    Ok(Body::new([PAYLOAD], code))
}

fn write_field(class: u32, slot: u32, value: W<'static>) -> [W<'static>; 4] {
    [
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]
}

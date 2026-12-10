//! Caller-scoped resource bundle factories over the linked deployment.

mod loader;

use anyhow::Context;

use super::*;
use crate::java::binary_archive::ResourceEntry;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        Signature, Value,
        collections::{list, locale::LOCALE_DESCRIPTOR},
        documents::nonnull,
        link::NULL_REF,
        platform::NamedModule,
        standard,
    },
};

const BUNDLE: Builtin = Builtin::Collections(ResourceBundle);
const LOCALE: Builtin = Builtin::Collections(Locale);
const LOCALE_EQUALS: &str = "(Ljava/lang/Object;)Z";
const BASE: u32 = 0;
const FAILURE: Builtin = Builtin::Collections(BundleSearchFailure);

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Source {
    Class(u32),
    Properties(ResourceEntry),
}

#[derive(Clone)]
pub(in crate::wasm::bytecode) struct Entry {
    pub name: String,
    pub source: Source,
    pub cache: u32,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Scope {
    Archive,
    Explicit,
    Named(NamedModule),
}

impl Scope {
    pub fn module_name(self) -> Option<&'static str> {
        match self {
            Self::Archive | Self::Explicit => None,
            Self::Named(module) => Some(module.name),
        }
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Request {
    Default,
    Explicit,
    ExplicitLoader,
    Clear,
}

impl Request {
    pub fn emit<R: Read + Seek>(
        self,
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        if matches!(self, Self::Clear) {
            let mut code = Vec::new();
            for entry in linker.bundle_entries(scope)? {
                code.extend([W::RefNull(NULL_REF), W::GlobalSet(entry.cache)]);
            }
            code.push(W::End);
            return Ok((
                Signature {
                    params: Vec::new(),
                    result: None,
                },
                Body::new([], code),
            ));
        }

        const REQUESTED: u32 = 1;
        const LOADER: u32 = 2;
        const FALLBACK: u32 = 3;
        const FOUND: u32 = 4;
        const CANDIDATE: u32 = 5;
        const TEXT: u32 = 6;
        const FAILURE_STATE: u32 = 7;
        const CAUSE: u32 = 8;
        let bundle = linker.classes.load_builtin(BUNDLE);
        let locale = linker.classes.load_builtin(LOCALE);
        let string = linker.runtime_string();
        let explicit = matches!(self, Self::Explicit | Self::ExplicitLoader);
        let mut params = vec![Value::Ref(string)];
        let mut code = Vec::new();
        nonnull(BASE, linker, &mut code);
        if explicit {
            params.push(Value::Ref(locale));
            nonnull(REQUESTED, linker, &mut code);
        }
        let scope = if matches!(self, Self::ExplicitLoader) {
            params.push(Value::Ref(
                linker.classes.load_builtin(Builtin::ClassLoader),
            ));
            nonnull(LOADER, linker, &mut code);
            Scope::Explicit
        } else {
            scope
        };
        let default = linker.call(
            bundle,
            &MethodRef {
                class: LOCALE.name().into(),
                name: "getDefault".into(),
                descriptor: LOCALE_DESCRIPTOR.into(),
            },
            false,
        )?;
        let path = linker.bundle_path(scope);
        let root = linker.object_constant(LOCALE, "ROOT").index;
        let equals = virtual_call(LOCALE, "equals", LOCALE_EQUALS, linker)?;
        let failure = linker.builtin_instance(FAILURE);
        code.extend([W::Call(default), W::LocalSet(FALLBACK)]);
        if !explicit {
            code.extend([W::LocalGet(FALLBACK), W::LocalSet(REQUESTED)]);
        }
        code.extend([
            W::StructNewDefault(failure),
            W::LocalSet(FAILURE_STATE),
            W::LocalGet(BASE),
            W::LocalGet(REQUESTED),
            W::LocalGet(FAILURE_STATE),
            W::LocalGet(LOADER),
            W::Call(path),
            W::LocalSet(FOUND),
        ]);
        if explicit {
            code.extend([
                W::LocalGet(REQUESTED),
                W::LocalGet(FALLBACK),
                W::Call(equals),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(FOUND),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::Call(linker.initialize(locale)),
                W::LocalGet(REQUESTED),
                W::GlobalGet(root),
                W::Call(equals),
                W::I32Eqz,
            ]);
            code.extend(get(bundle, BUNDLE_LOCALE, FOUND));
            code.extend([
                W::GlobalGet(root),
                W::Call(equals),
                W::I32And,
                W::End,
                W::If(BlockType::Empty),
                W::LocalGet(BASE),
                W::LocalGet(FALLBACK),
                W::LocalGet(FAILURE_STATE),
                W::LocalGet(LOADER),
                W::Call(path),
                W::LocalTee(CANDIDATE),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(CANDIDATE),
                W::LocalSet(FOUND),
                W::End,
                W::End,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(FOUND),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(REQUESTED),
            W::Call(virtual_call(
                LOCALE,
                "toString",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::LocalSet(TEXT),
        ]);
        let (exception, init) = constructor(
            bundle,
            Builtin::MissingResourceException,
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)V",
            linker,
        )?;
        code.extend(get(failure, 0, FAILURE_STATE));
        code.push(W::LocalTee(CAUSE));
        linker.type_test(exception, &mut code);
        code.extend([
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::LocalSet(CAUSE),
            W::End,
        ]);
        code.extend([
            W::StructNewDefault(exception),
            W::LocalTee(FOUND),
            W::Call(concat::word("Can't find bundle for base name ", linker)),
            W::LocalGet(BASE),
            W::Call(concat::word(", locale ", linker)),
            W::LocalGet(TEXT),
            W::Call(linker.concatenate_strings(4)),
            W::LocalGet(BASE),
            W::Call(concat::word("_", linker)),
            W::LocalGet(TEXT),
            W::Call(linker.concatenate_strings(3)),
            W::Call(concat::word("", linker)),
            W::LocalGet(CAUSE),
            W::Call(init),
            W::LocalGet(FOUND),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(FOUND),
            W::End,
        ]);
        let locals = vec![PAYLOAD; CAUSE as usize + 1 - params.len()];
        Ok((
            Signature {
                params,
                result: Some(Value::Ref(bundle)),
            },
            Body::new(locals, code),
        ))
    }
}

pub(in crate::wasm::bytecode) fn path<R: Read + Seek>(
    scope: Scope,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const REQUESTED: u32 = 1;
    const FAILURE_STATE: u32 = 2;
    const LOADER: u32 = 3;
    const CANDIDATES: u32 = 4;
    const INDEX: u32 = 5;
    const PARENT: u32 = 6;
    const FOUND: u32 = 7;
    const CANDIDATE_LOCALE: u32 = 8;
    let bundle = linker.classes.load_builtin(BUNDLE);
    let failure = linker.classes.load_builtin(FAILURE);
    let locale = linker.classes.load_builtin(LOCALE);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let array = list::arrays(linker)?;
    let lookup = linker.bundle_candidate(scope);
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let mut code = Vec::new();
    if scope == Scope::Explicit {
        let application = linker.application_loader();
        let application = linker.loader(application);
        let archive = linker.bundle_path(Scope::Archive);
        code.extend([
            W::LocalGet(LOADER),
            W::Call(application),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(BASE),
            W::LocalGet(REQUESTED),
            W::LocalGet(FAILURE_STATE),
            W::LocalGet(LOADER),
            W::Call(archive),
            W::Return,
            W::End,
        ]);
    }
    code.extend(standard::text(BASE, string, chars));
    code.extend([
        W::LocalGet(REQUESTED),
        cast(locale),
        W::Call(concat::word("", linker)),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(Import::BundleCandidates)),
        W::LocalSet(CANDIDATES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(CANDIDATES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    let part = |offset| {
        [
            W::LocalGet(CANDIDATES),
            cast(array),
            W::LocalGet(INDEX),
            W::I32Const(offset),
            W::I32Add,
            W::ArrayGet(array),
        ]
    };
    code.extend(part(2));
    code.push(W::LocalSet(CANDIDATE_LOCALE));
    code.extend(part(0));
    code.extend(part(1));
    code.extend([
        W::LocalGet(BASE),
        W::LocalGet(CANDIDATE_LOCALE),
        W::LocalGet(PARENT),
        W::LocalGet(FAILURE_STATE),
    ]);
    if scope == Scope::Explicit {
        code.push(W::LocalGet(LOADER));
    }
    code.extend([
        W::Call(lookup),
        W::LocalTee(FOUND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FOUND),
        W::LocalSet(PARENT),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(3),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PARENT),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(string),
                Value::Ref(locale),
                Value::Ref(failure),
                Value::Ref(loader),
            ],
            result: Some(Value::Ref(bundle)),
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn candidate<R: Read + Seek>(
    scope: Scope,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    if scope == Scope::Explicit {
        return loader::candidate(linker);
    }
    const STATE: u32 = 5;
    const CAUGHT: u32 = 6;
    let string = linker.runtime_string();
    let locale = linker.classes.load_builtin(LOCALE);
    let bundle = linker.classes.load_builtin(BUNDLE);
    let failure = linker.classes.load_builtin(FAILURE);
    let exception = linker.exception(Builtin::Exception);
    let linkage = linker.exception(Builtin::LinkageError);
    let equals = linker.string_equals();
    let mut code = Vec::new();
    let entries = linker.bundle_entries(scope)?;
    for properties in [false, true] {
        for name_parameter in [0, 1] {
            // The secondary name is only used for legacy ISO language code aliases.
            if name_parameter == 1 {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
            }
            for entry in entries
                .iter()
                .filter(|entry| matches!(entry.source, Source::Properties(_)) == properties)
            {
                let name = linker
                    .string_literal(&entry.name.encode_utf16().collect::<Vec<_>>())
                    .1;
                let factory = linker.bundle_factory(entry.source, entry.cache);
                code.extend([
                    W::LocalGet(name_parameter),
                    W::Call(name),
                    W::Call(equals),
                    W::If(BlockType::Empty),
                ]);
                exceptions::open_catch(&mut code);
                code.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::Call(factory),
                    W::Return,
                ]);
                exceptions::close_catch(&mut code);
                code.push(W::LocalTee(CAUGHT));
                linker.type_test(exception, &mut code);
                code.push(W::LocalGet(CAUGHT));
                linker.type_test(linkage, &mut code);
                code.extend([
                    W::I32Or,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(CAUGHT),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
                code.extend(get(failure, 0, STATE));
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(STATE),
                    cast(failure),
                    W::LocalGet(CAUGHT),
                    set(failure, 0),
                    W::End,
                    W::End,
                ]);
            }
            if name_parameter == 1 {
                code.push(W::End);
            }
        }
    }
    code.extend([W::RefNull(NULL_REF), W::End]);
    let params = vec![
        Value::Ref(string),
        Value::Ref(string),
        Value::Ref(string),
        Value::Ref(locale),
        Value::Ref(bundle),
        Value::Ref(failure),
    ];
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(bundle)),
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn factory<R: Read + Seek>(
    source: Source,
    cache: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const LOCALE_ARG: u32 = 1;
    const PARENT: u32 = 2;
    const ENTRY: u32 = 3;
    const FOUND: u32 = 4;
    const CACHE_BASE: u32 = 0;
    const CACHE_LOCALE: u32 = 1;
    const CACHE_VALUE: u32 = 2;
    const CACHE_NEXT: u32 = 3;
    let bundle = linker.classes.load_builtin(BUNDLE);
    let locale = linker.classes.load_builtin(LOCALE);
    let entry = linker.builtin_instance(Builtin::Collections(BundleCacheEntry));
    let string = linker.runtime_string();
    let locale_equals = virtual_call(LOCALE, "equals", LOCALE_EQUALS, linker)?;
    let mut code = vec![
        W::GlobalGet(cache),
        W::LocalSet(ENTRY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(BASE),
    ];
    code.extend(get(entry, CACHE_BASE, ENTRY));
    code.extend([W::Call(linker.string_equals()), W::LocalGet(LOCALE_ARG)]);
    code.extend(get(entry, CACHE_LOCALE, ENTRY));
    code.extend([W::Call(locale_equals), W::I32And, W::If(BlockType::Empty)]);
    code.extend(get(entry, CACHE_VALUE, ENTRY));
    code.extend([W::Return, W::End]);
    code.extend(get(entry, CACHE_NEXT, ENTRY));
    code.extend([W::LocalSet(ENTRY), W::Br(0), W::End, W::End]);
    match source {
        Source::Class(class) => {
            let class_name = linker.classes.name(class).to_owned();
            linker.allocate(class, &class_name)?;
            let init = linker
                .construct(
                    class,
                    &MethodRef {
                        class: class_name,
                        name: "<init>".into(),
                        descriptor: "()V".into(),
                    },
                    class,
                    class,
                )?
                .context("missing resource bundle constructor")?;
            code.extend([
                W::Call(linker.initialize(class)),
                W::StructNewDefault(class),
                W::LocalTee(FOUND),
                W::Call(init),
            ]);
        }
        Source::Properties(resource) => {
            let (data, _, _, _) = linker.classes.read_resource(resource)?;
            let length = i32::try_from(data.len()).context("oversized properties resource")?;
            let data = linker.passive_data(data);
            let bytes = linker.classes.load("[B")?;
            let (stream, stream_init) =
                constructor(bundle, Builtin::ByteArrayInputStream, "([B)V", linker)?;
            let (property, property_init) = constructor(
                bundle,
                Builtin::Collections(PropertyResourceBundle),
                "(Ljava/io/InputStream;)V",
                linker,
            )?;
            code.extend([
                W::StructNewDefault(stream),
                W::LocalTee(ENTRY),
                W::I32Const(0),
                W::I32Const(length),
                W::ArrayNewData {
                    array_type_index: bytes,
                    array_data_index: data,
                },
                W::Call(stream_init),
                W::StructNewDefault(property),
                W::LocalTee(FOUND),
                W::LocalGet(ENTRY),
                W::Call(property_init),
            ]);
        }
    }
    code.extend([
        W::LocalGet(FOUND),
        cast(bundle),
        W::LocalGet(BASE),
        set(bundle, BASE_NAME),
        W::LocalGet(FOUND),
        cast(bundle),
        W::LocalGet(LOCALE_ARG),
        set(bundle, BUNDLE_LOCALE),
    ]);
    code.extend(get(bundle, BUNDLE_PARENT, FOUND));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(FOUND),
        cast(bundle),
        W::LocalGet(PARENT),
        set(bundle, BUNDLE_PARENT),
        W::End,
        W::LocalGet(BASE),
        W::LocalGet(LOCALE_ARG),
        W::LocalGet(FOUND),
        W::GlobalGet(cache),
        W::RefNull(NULL_REF),
        W::StructNew(entry),
        W::GlobalSet(cache),
        W::LocalGet(FOUND),
        W::End,
    ]);
    let params = vec![Value::Ref(string), Value::Ref(locale), Value::Ref(bundle)];
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(bundle)),
        },
        Body::new([PAYLOAD; 2], code),
    ))
}

//! Candidate lookup through an explicit Java class loader.

use super::*;

const ALTERNATE: u32 = 1;
const BASE_NAME_ARG: u32 = 2;
const LOCALE_ARG: u32 = 3;
const PARENT: u32 = 4;
const STATE: u32 = 5;
const LOADER: u32 = 6;
const ENTRY: u32 = 7;
const FOUND: u32 = 8;
const CLASS: u32 = 9;
const STREAM: u32 = 10;
const CAUGHT: u32 = 11;

const CACHE_BASE: u32 = 0;
const CACHE_LOCALE: u32 = 1;
const CACHE_VALUE: u32 = 2;
const CACHE_NEXT: u32 = 3;
const CACHE_LOADER: u32 = 4;

pub(super) fn candidate<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let string = linker.runtime_string();
    let locale = linker.classes.load_builtin(LOCALE);
    let bundle = linker.classes.load_builtin(BUNDLE);
    let failure = linker.classes.load_builtin(FAILURE);
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let entry = linker.builtin_instance(Builtin::Collections(BundleCacheEntry));
    let cache = linker.global(Value::Ref(entry));
    let equals = linker.string_equals();
    let locale_equals = virtual_call(LOCALE, "equals", LOCALE_EQUALS, linker)?;
    let mut code = vec![
        W::GlobalGet(cache),
        W::LocalSet(ENTRY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(LOADER),
    ];
    code.extend(get(entry, CACHE_LOADER, ENTRY));
    code.extend([W::RefEq, W::LocalGet(BASE_NAME_ARG)]);
    code.extend(get(entry, CACHE_BASE, ENTRY));
    code.extend([W::Call(equals), W::I32And, W::LocalGet(LOCALE_ARG)]);
    code.extend(get(entry, CACHE_LOCALE, ENTRY));
    code.extend([W::Call(locale_equals), W::I32And, W::If(BlockType::Empty)]);
    code.extend(get(entry, CACHE_VALUE, ENTRY));
    code.extend([W::Return, W::End]);
    code.extend(get(entry, CACHE_NEXT, ENTRY));
    code.extend([W::LocalSet(ENTRY), W::Br(0), W::End, W::End]);

    code.push(W::Block(BlockType::Empty));
    for properties in [false, true] {
        for name in [BASE, ALTERNATE] {
            if name == ALTERNATE {
                code.extend([
                    W::LocalGet(name),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
            }
            code.push(W::Block(BlockType::Empty));
            exceptions::open_catch(&mut code);
            if properties {
                read_properties(name, linker, &mut code)?;
            } else {
                instantiate(name, linker, &mut code)?;
            }
            code.push(W::Br(2));
            exceptions::close_catch(&mut code);
            code.push(W::LocalSet(CAUGHT));
            remember_failure(!properties, linker, &mut code);
            code.push(W::End);
            code.extend([W::LocalGet(FOUND), W::RefIsNull, W::I32Eqz]);
            if name == ALTERNATE {
                code.extend([W::BrIf(1), W::End]);
            } else {
                code.push(W::BrIf(0));
            }
        }
    }
    code.extend([W::RefNull(NULL_REF), W::Return, W::End]);

    code.extend([
        W::LocalGet(FOUND),
        cast(bundle),
        W::LocalGet(BASE_NAME_ARG),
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
        W::LocalGet(BASE_NAME_ARG),
        W::LocalGet(LOCALE_ARG),
        W::LocalGet(FOUND),
        W::GlobalGet(cache),
        W::LocalGet(LOADER),
        W::StructNew(entry),
        W::GlobalSet(cache),
        W::LocalGet(FOUND),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(string),
                Value::Ref(string),
                Value::Ref(string),
                Value::Ref(locale),
                Value::Ref(bundle),
                Value::Ref(failure),
                Value::Ref(loader),
            ],
            result: Some(Value::Ref(bundle)),
        },
        Body::new([PAYLOAD; 5], code),
    ))
}

fn instantiate<R: Read + Seek>(
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let load = virtual_call(
        Builtin::ClassLoader,
        "loadClass",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        linker,
    )?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    let bundle = linker.classes.load_builtin(BUNDLE);
    let get_name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(LOADER),
        W::LocalGet(name),
        W::Call(load),
        W::LocalSet(CLASS),
        W::Call(linker.class_mirror(bundle).1),
        W::LocalGet(CLASS),
        W::Call(assignable),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CLASS),
        W::Call(get_name),
        W::Call(concat::word(" cannot be cast to ResourceBundle", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(CAUGHT),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassCastException),
        W::LocalGet(CAUGHT),
        code,
    );
    code.extend([W::End, W::Block(BlockType::Empty)]);
    for source in linker.bundle_entries(Scope::Archive)? {
        let Source::Class(class) = source.source else {
            continue;
        };
        let class_name = linker.classes.name(class).to_owned();
        linker.allocate(class, &class_name)?;
        let method = MethodRef {
            class: class_name,
            name: "<init>".into(),
            descriptor: "()V".into(),
        };
        let initialize = linker
            .construct(class, &method, class, class)?
            .context("resource bundle requires its no-arg constructor")?;
        code.extend([
            W::LocalGet(CLASS),
            W::Call(linker.class_mirror(class).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Call(linker.initialize(class)),
            W::StructNewDefault(class),
            W::LocalTee(FOUND),
            W::Call(initialize),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::Call(concat::word(
            "public no-arg constructor does not exist in ",
            linker,
        )),
        W::LocalGet(CLASS),
        W::Call(get_name),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(CAUGHT),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::InstantiationException),
        W::LocalGet(CAUGHT),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn read_properties<R: Read + Seek>(
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bundle = linker.classes.load_builtin(BUNDLE);
    let (property, initialize) = constructor(
        bundle,
        Builtin::Collections(PropertyResourceBundle),
        "(Ljava/io/InputStream;)V",
        linker,
    )?;
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    let modern = linker.classes.target_release() >= 9;
    let resource = if modern {
        virtual_call(
            Builtin::ClassLoader,
            "getResource",
            "(Ljava/lang/String;)Ljava/net/URL;",
            linker,
        )?
    } else {
        virtual_call(
            Builtin::ClassLoader,
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
            linker,
        )?
    };
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    code.push(W::Block(BlockType::Empty));
    code.extend([
        W::LocalGet(LOADER),
        W::LocalGet(name),
        W::I32Const(i32::from(b'.')),
        W::I32Const(i32::from(b'/')),
        W::Call(replace),
        W::Call(concat::word(".properties", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::Call(resource),
        W::LocalTee(STREAM),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    if modern {
        let connection = virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            linker,
        )?;
        let stream = virtual_call(
            Builtin::UrlConnection,
            "getInputStream",
            "()Ljava/io/InputStream;",
            linker,
        )?;
        code.extend([
            W::LocalGet(STREAM),
            W::Call(connection),
            W::Call(stream),
            W::LocalTee(STREAM),
            W::RefIsNull,
            W::BrIf(0),
        ]);
    }
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(property),
        W::LocalTee(CLASS),
        W::LocalGet(STREAM),
        W::Call(initialize),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(CAUGHT),
        W::LocalGet(STREAM),
        W::Call(close),
        W::LocalGet(CAUGHT),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STREAM),
        W::Call(close),
        W::LocalGet(CLASS),
        W::LocalSet(FOUND),
        W::End,
    ]);
    Ok(())
}

fn remember_failure<R: Read + Seek>(
    class: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let failure = linker.classes.load_builtin(FAILURE);
    let exception = linker.exception(Builtin::Exception);
    let linkage = linker.exception(Builtin::LinkageError);
    code.push(W::LocalGet(CAUGHT));
    linker.type_test(exception, code);
    code.push(W::LocalGet(CAUGHT));
    linker.type_test(linkage, code);
    code.extend([
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUGHT),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if class {
        code.push(W::LocalGet(CAUGHT));
        let missing = linker.classes.load_builtin(Builtin::ClassNotFoundException);
        linker.type_test(missing, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    }
    code.extend(get(failure, 0, STATE));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(STATE),
        cast(failure),
        W::LocalGet(CAUGHT),
        set(failure, 0),
        W::End,
    ]);
    if class {
        code.push(W::End);
    }
}

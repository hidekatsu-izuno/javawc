//! Service configurations visible through a runtime class loader.
use super::*;
mod factory;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{boxing::Primitive, documents, instant::static_call, standard},
};

pub(in crate::wasm::bytecode) fn signature(helper: Helper) -> Signature {
    let object = Value::Ref(OBJECT);
    Signature {
        params: if helper == Helper::Construct {
            vec![object, object]
        } else {
            vec![object, Value::Int]
        },
        result: Some(if helper == Helper::Discover {
            Value::Int
        } else {
            object
        }),
    }
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    helper: Helper,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let loader = linker.classes.load_builtin(Builtin::Services(Loader));
    let mut code = Vec::new();
    exceptions::open_catch(&mut code);
    let locals = match helper {
        Helper::Discover => discover(loader, linker, &mut code)?,
        Helper::Resolve => {
            resolve(loader, linker, &mut code)?;
            vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]
        }
        Helper::Construct => {
            if linker.classes.target_release() >= 9 {
                factory::invoke(loader, linker, &mut code)?;
            }
            code.extend([
                W::LocalGet(0),
                W::Call(invoke_virtual(
                    Builtin::Class,
                    "newInstance",
                    ELEMENT,
                    linker,
                )?),
                W::Return,
            ]);
            vec![PAYLOAD; 2]
        }
        _ => unreachable!(),
    };
    exceptions::close_catch(&mut code);
    let cause = 2;
    code.push(W::LocalSet(cause));
    if helper == Helper::Resolve {
        code.extend([
            W::LocalGet(cause),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::ClassNotFoundException),
            )),
            W::If(BlockType::Empty),
        ]);
        code.extend(get(loader, SERVICE_NAME, 0));
        code.extend([
            W::Call(concat::word(": Provider ", linker)),
            W::LocalGet(3),
            W::Call(concat::word(" not found", linker)),
            W::Call(linker.concatenate_strings(4)),
            W::LocalSet(3),
        ]);
        configuration_error(3, linker, &mut code);
        code.extend([W::Return, W::End]);
        if linker.classes.target_release() >= 9 {
            // Module-backed providers wrap linkage failures during class
            // loading. Class-path providers propagate the original error.
            code.extend(get(loader, MODULE_NAMES, 0));
            code.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::LocalGet(cause),
                W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::LinkageError))),
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            code.extend(get(loader, SERVICE_NAME, 0));
            code.extend([
                W::Call(concat::word(": Unable to load ", linker)),
                W::LocalGet(3),
                W::Call(linker.concatenate_strings(3)),
                W::LocalSet(3),
            ]);
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::ServiceConfigurationError),
                W::LocalGet(cause),
                W::LocalGet(3),
                true,
            ));
            code.extend([W::Return, W::End]);
            code.extend([
                W::LocalGet(cause),
                W::RefTestNonNull(HeapType::Concrete(
                    linker.exception(Builtin::NoSuchMethodException),
                )),
                W::If(BlockType::Empty),
            ]);
            code.extend(get(loader, SERVICE_NAME, 0));
            code.extend([
                W::Call(concat::word(": ", linker)),
                W::LocalGet(3),
                W::Call(concat::word(
                    " Unable to get public no-arg constructor",
                    linker,
                )),
                W::Call(linker.concatenate_strings(4)),
                W::LocalSet(3),
            ]);
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::ServiceConfigurationError),
                W::LocalGet(cause),
                W::LocalGet(3),
                true,
            ));
            code.extend([
                W::Return,
                W::End,
                W::LocalGet(cause),
                W::RefTestNonNull(HeapType::Concrete(
                    linker.exception(Builtin::ServiceConfigurationError),
                )),
                W::If(BlockType::Empty),
                W::LocalGet(cause),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(cause), W::Throw(exceptions::TAG)]);
    } else if helper == Helper::Discover {
        discovery_failure(loader, cause, linker, &mut code)?;
    } else {
        if linker.classes.target_release() >= 9 {
            factory::failure(linker, &mut code)?;
        }
        let mirror = linker.classes.load_builtin(Builtin::Class);
        code.extend(get(mirror, CLASS_NAME, 1));
        code.push(W::Call(concat::word(": Provider ", linker)));
        code.extend(get(mirror, CLASS_NAME, 0));
        code.extend([
            W::Call(concat::word(" could not be instantiated", linker)),
            W::Call(linker.concatenate_strings(4)),
            W::LocalSet(3),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::ServiceConfigurationError),
            W::LocalGet(cause),
            W::LocalGet(3),
            true,
        ));
        code.push(W::Throw(exceptions::TAG));
    }
    code.push(W::End);
    Ok((signature(helper), Body::new(locals, code)))
}

// A failed getResources call leaves CONFIGS unset so the next lookup
// retries it. A failed read consumes just the current URL.
fn discovery_failure<R: Read + Seek>(
    loader: u32,
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let modern = linker.classes.target_release() >= 9;
    let error = linker.exception(Builtin::ServiceConfigurationError);
    let scratch = 3;
    code.extend([
        W::LocalGet(cause),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::If(BlockType::Empty),
    ]);
    code.extend(get(loader, SERVICE_NAME, 0));
    code.extend(get(loader, CONFIGS, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(": Error locating configuration files", linker)),
        W::Else,
        W::Call(concat::word(
            if modern {
                ": Error accessing configuration file"
            } else {
                ": Error reading configuration file"
            },
            linker,
        )),
        W::End,
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    code.extend(exceptions::new_throwable(
        error,
        W::LocalGet(cause),
        W::LocalGet(scratch),
        true,
    ));
    code.extend([
        W::LocalSet(cause),
        W::Else,
        W::LocalGet(cause),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
    ]);
    // Discard any names read before the I/O error. The requested index
    // is the start of this file because discovery drains one file at a time.
    code.extend(get(loader, NAMES, 0));
    code.extend([
        W::LocalSet(scratch),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(scratch),
        W::Call(cache_method(linker, "size", "()I")?),
        W::LocalGet(1),
        W::I32LeU,
        W::BrIf(1),
        W::LocalGet(scratch),
        W::LocalGet(1),
        W::Call(cache_method(linker, "remove", "(I)Ljava/lang/Object;")?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    if modern {
        // hasNext reports a pending item until next consumes the error.
        code.extend([
            W::LocalGet(scratch),
            W::LocalGet(cause),
            W::Call(cache_method(linker, "add", "(Ljava/lang/Object;)Z")?),
            W::Drop,
            W::I32Const(1),
        ]);
    } else {
        code.extend([W::LocalGet(cause), W::Throw(exceptions::TAG)]);
    }
    Ok(())
}

fn configuration_error<R: Read + Seek>(
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ServiceConfigurationError),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        false,
    ));
}

// Entries start as binary names. Since Java 9, hasNext caches a class mirror,
// a factory Method or a pending error without running initializers.
fn resolve<R: Read + Seek>(
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(loader, NAMES, 0));
    code.extend([
        W::LocalGet(1),
        W::Call(cache_method(linker, "get", "(I)Ljava/lang/Object;")?),
        W::LocalTee(3),
        W::RefTestNonNull(HeapType::Concrete(linker.runtime_string())),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
    ]);
    code.extend(get(loader, SOURCE, 0));
    code.extend([
        W::LocalGet(3),
        W::Call(invoke_virtual(
            Builtin::ClassLoader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(2),
    ]);
    if linker.classes.target_release() >= 9 {
        let module = Builtin::Language(language::Class::Module);
        code.extend([
            W::LocalGet(2),
            W::Call(invoke_virtual(
                Builtin::Class,
                "getModule",
                "()Ljava/lang/Module;",
                linker,
            )?),
            W::Call(invoke_virtual(module, "isNamed", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    if linker.classes.target_release() >= 9 {
        factory::resolve(loader, linker, code)?;
    }
    code.extend(get(loader, SERVICE, 0));
    code.extend([
        W::LocalGet(2),
        W::Call(invoke_virtual(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    if linker.classes.target_release() >= 9 {
        // Provider.type() requires a usable constructor but must not run
        // initializers. Java 8 defers access checks to Class.newInstance.
        let (lookup, _) = linker.no_arg_constructor(OBJECT, true)?;
        code.extend([
            W::LocalGet(2),
            W::RefNull(NULL_REF),
            W::Call(lookup),
            W::Drop,
        ]);
    }
    code.extend([W::LocalGet(2), W::Return, W::End]);
    code.extend(get(loader, SERVICE_NAME, 0));
    code.push(W::Call(concat::word(
        if linker.classes.target_release() < 9 {
            ": Provider "
        } else {
            ": "
        },
        linker,
    )));
    code.extend([
        W::LocalGet(3),
        W::Call(concat::word(" not a subtype", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(3),
    ]);
    configuration_error(3, linker, code);
    code.push(W::Return);
    Ok(())
}

fn discover<R: Read + Seek>(
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const N: u32 = 2;
    const URLS: u32 = 3;
    const INPUT: u32 = 4;
    const READER: u32 = 5;
    const LINE: u32 = 6;
    const HASH: u32 = 7;
    const URL: u32 = 8;
    const NUMBER: u32 = 9;
    const START: u32 = 10;
    const ERROR: u32 = 11;
    const VISITED: u32 = 12;
    let modern = linker.classes.target_release() >= 9;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let remove = cache_method(linker, "remove", "(I)Ljava/lang/Object;")?;
    let size = cache_method(linker, "size", "()I")?;
    let add = cache_method(linker, "add", "(Ljava/lang/Object;)Z")?;
    let close = invoke_virtual(
        Builtin::Document(documents::Class::BufferedReader),
        "close",
        "()V",
        linker,
    )?;
    // Built-in loader scopes use the linked catalogue. Custom loaders
    // (scope zero) may supply configurations through getResources overrides.
    let class_loader = linker.classes.load_builtin(Builtin::ClassLoader);
    code.extend(get(loader, SOURCE, 0));
    code.extend([
        W::LocalTee(URLS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class_loader, LOADER_SCOPE, URLS));
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    let list = Builtin::Collections(collections::Class::ArrayList);
    let enumeration = Builtin::Collections(collections::Class::Enumeration);
    let input = Builtin::Document(documents::Class::InputStreamReader);
    let reader = Builtin::Document(documents::Class::BufferedReader);
    let (list_type, new_list) = collections::constructor(loader, list, "()V", linker)?;
    let (input_type, new_input) = collections::constructor(
        loader,
        input,
        "(Ljava/io/InputStream;Ljava/lang/String;)V",
        linker,
    )?;
    let (reader_type, new_reader) =
        collections::constructor(loader, reader, "(Ljava/io/Reader;)V", linker)?;
    code.extend(get(loader, NAMES, 0));
    code.extend([
        W::LocalTee(N),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list_type),
        W::LocalTee(N),
        W::Call(new_list),
        W::LocalGet(0),
        cast(loader),
        W::LocalGet(N),
        set(loader, NAMES),
        W::StructNewDefault(list_type),
        W::LocalTee(VISITED),
        W::Call(new_list),
        W::LocalGet(0),
        cast(loader),
        W::LocalGet(VISITED),
        set(loader, SEEN),
    ]);
    // Module-path providers come from descriptors. Do not also scan class
    // path resources, which could expose unrelated or undeclared providers.
    code.extend(get(loader, MODULE_NAMES, 0));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(N),
    ]);
    code.extend(get(loader, MODULE_NAMES, 0));
    code.extend([
        W::Call(cache_method(linker, "addAll", "(Ljava/util/Collection;)Z")?),
        W::Drop, W::End, W::End,
    ]);
    code.extend(get(loader, SEEN, 0));
    code.push(W::LocalSet(VISITED));
    code.extend(get(loader, CONFIGS, 0));
    // Read only as many configuration files as the caller needs.
    code.extend([
        W::LocalSet(URLS),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(N),
        W::Call(size),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    if modern {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(linker.service_helper(Helper::Resolve)),
            W::LocalTee(ERROR),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(N),
            W::LocalGet(1),
            W::Call(remove),
            W::Drop,
            W::Br(2),
            W::End,
            W::LocalGet(N),
            W::LocalGet(1),
            W::LocalGet(ERROR),
            W::Call(cache_method(
                linker,
                "set",
                "(ILjava/lang/Object;)Ljava/lang/Object;",
            )?),
            W::Drop,
        ]);
    }
    code.extend([
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(loader, MODULE_NAMES, 0));
    code.extend([
        W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End,
        W::LocalGet(URLS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(loader),
    ]);
    code.extend(get(loader, SOURCE, 0));
    code.push(W::Call(concat::word(
        crate::java::services::CONFIGURATIONS,
        linker,
    )));
    code.extend(get(loader, SERVICE_NAME, 0));
    code.extend([
        W::Call(linker.concatenate_strings(2)),
        W::Call(invoke_virtual(
            Builtin::ClassLoader,
            "getResources",
            "(Ljava/lang/String;)Ljava/util/Enumeration;",
            linker,
        )?),
        W::LocalTee(URLS),
        set(loader, CONFIGS),
        W::End,
        W::LocalGet(URLS),
        W::Call(invoke_virtual(
            enumeration,
            "hasMoreElements",
            "()Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(N),
        W::Call(size),
        W::LocalSet(START),
        W::I32Const(0),
        W::LocalSet(NUMBER),
        W::StructNewDefault(input_type),
        W::LocalTee(INPUT),
        W::LocalGet(URLS),
        W::Call(invoke_virtual(enumeration, "nextElement", ELEMENT, linker)?),
        W::LocalTee(URL),
        W::Call(invoke_virtual(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            linker,
        )?),
        W::Call(concat::word("UTF-8", linker)),
        W::Call(new_input),
        W::StructNewDefault(reader_type),
        W::LocalTee(READER),
        W::LocalGet(INPUT),
        W::Call(new_reader),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(READER),
        W::Call(invoke_virtual(
            reader,
            "readLine",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(LINE),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(LINE),
        W::LocalGet(NUMBER),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(NUMBER),
        W::I32Const(35),
        W::Call(invoke_virtual(Builtin::String, "indexOf", "(I)I", linker)?),
        W::LocalTee(HASH),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(LINE),
        W::I32Const(0),
        W::LocalGet(HASH),
        W::Call(invoke_virtual(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(LINE),
        W::End,
        W::LocalGet(LINE),
        W::Call(invoke_virtual(
            Builtin::String,
            "trim",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(LINE),
        W::Call(invoke_virtual(Builtin::String, "isEmpty", "()Z", linker)?),
        W::BrIf(0),
    ]);
    code.extend(standard::text(LINE, string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ServiceProviderNameError)),
        W::LocalTee(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(loader, SERVICE_NAME, 0));
    code.extend([
        W::Call(concat::word(": ", linker)),
        W::LocalGet(URL),
        W::Call(invoke_virtual(
            Builtin::Url,
            "toExternalForm",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(concat::word(":", linker)),
        W::LocalGet(NUMBER),
        W::Call(static_call(
            loader,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Call(concat::word(": ", linker)),
        W::LocalGet(ERROR),
        cast(chars),
        W::StructNew(string),
        W::Call(linker.concatenate_strings(7)),
        W::LocalSet(ERROR),
    ]);
    code.extend([W::LocalGet(READER), W::Call(close)]);
    configuration_error(ERROR, linker, code);
    code.push(W::Throw(exceptions::TAG));
    code.extend([
        W::End,
        W::LocalGet(VISITED),
        W::LocalGet(LINE),
        W::Call(cache_method(linker, "contains", "(Ljava/lang/Object;)Z")?),
        W::BrIf(0),
    ]);
    if modern {
        code.extend([
            W::LocalGet(VISITED),
            W::LocalGet(LINE),
            W::Call(add),
            W::Drop,
        ]);
    } else {
        // Java 8 only remembers successful instances across files. Within
        // this file, suppress duplicates even before construction starts.
        code.extend([
            W::LocalGet(N),
            W::LocalGet(LINE),
            W::Call(cache_method(
                linker,
                "lastIndexOf",
                "(Ljava/lang/Object;)I",
            )?),
            W::LocalGet(START),
            W::I32GeS,
            W::BrIf(0),
        ]);
    }
    code.extend([
        W::LocalGet(N),
        W::LocalGet(LINE),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(READER),
        W::Call(close),
        W::Br(0),
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

//! Ordered JDBC driver registration with immutable snapshots during callbacks.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::Settings;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Body, Signature, Value,
        classes::OBJECT,
        collections, concat,
        documents::{cast, nonnull, throw, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
        monitor, services,
    },
};

const ARRAY: &str = "[Ljava/lang/Object;";
const DRIVER: &str = "java/sql/Driver";
const ACTION: &str = "java/sql/DriverAction";
const PROPERTIES: Builtin = Builtin::Collections(collections::Class::Properties);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Operation {
    Register(bool),
    Deregister,
    Enumerate(bool),
    Find,
    Connect(u8),
}

impl Operation {
    fn params(self) -> u32 {
        match self {
            Self::Register(action) => 1 + u32::from(action),
            Self::Deregister | Self::Find => 1,
            Self::Enumerate(_) => 0,
            Self::Connect(params) => u32::from(params),
        }
    }

    pub fn caller_sensitive(self) -> bool {
        !matches!(self, Self::Register(_))
    }

    fn returns_value(self) -> bool {
        !matches!(self, Self::Register(_) | Self::Deregister)
    }

    pub(in crate::wasm::bytecode) fn caller_body<R: Read + Seek>(
        self,
        scope: u8,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let settings = linker.jdbc_settings();
        let mut code = Vec::new();
        let locals = self.emit(settings, scope, linker, &mut code)?;
        code.push(W::End);
        Ok((
            Signature {
                params: vec![Value::Ref(OBJECT); self.params() as usize],
                result: self.returns_value().then_some(Value::Ref(OBJECT)),
            },
            Body::new(locals, code),
        ))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        settings: Settings,
        scope: u8,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load(ARRAY)?;
        match self {
            Self::Register(action) => register(settings, array, action, linker, code),
            Self::Deregister => deregister(settings, array, scope, linker, code),
            Self::Enumerate(stream) => enumerate(settings, array, scope, stream, linker, code),
            Self::Find | Self::Connect(_) => select(self, settings, array, scope, linker, code),
        }
    }
}

fn static_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        0,
        &MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        owner.is_interface(),
    )
}

fn construct<R: Read + Seek>(
    owner: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(owner);
    let initializer = linker
        .construct(
            0,
            &MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("JDBC helper constructor");
    Ok((class, initializer))
}

fn snapshot(settings: Settings, array: u32, local: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::GlobalGet(settings.drivers),
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::LocalSet(local),
        W::End,
        W::LocalGet(local),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
}

fn item(array: u32, snapshot: u32, index: u32, action: bool, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(snapshot), cast(array), W::LocalGet(index)]);
    if action {
        code.extend([W::I32Const(1), W::I32Add]);
    }
    code.push(W::ArrayGet(array));
}

fn advance(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
    ]);
}

fn registry_lock<R: Read + Seek>(
    settings: Settings,
    enter: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if enter {
        let object = linker.builtin_instance(Builtin::Object);
        code.extend([
            W::GlobalGet(settings.driver_lock),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(object),
            W::GlobalSet(settings.driver_lock),
            W::End,
        ]);
    }
    let operation = if enter {
        monitor::Operation::Enter
    } else {
        monitor::Operation::Exit
    };
    code.extend([
        W::GlobalGet(settings.driver_lock),
        W::Call(linker.monitor(operation)),
    ]);
}

fn find(array: u32, snapshot: u32, length: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
    item(array, snapshot, index, false, code);
    code.extend([W::LocalGet(0), W::RefEq, W::BrIf(1)]);
    advance(index, code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn register<R: Read + Seek>(
    settings: Settings,
    array: u32,
    action: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let old = 1 + u32::from(action);
    let new = old + 1;
    let length = old + 2;
    let index = old + 3;
    nonnull(0, linker, code);
    linker.publish_shared_object(0, code);
    if action {
        linker.publish_shared_object(1, code);
    }
    snapshot(settings, array, old, length, code);
    find(array, old, length, index, code);
    code.extend([
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(length),
        W::I32Const(2),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(new),
        cast(array),
        W::I32Const(0),
        W::LocalGet(old),
        cast(array),
        W::I32Const(0),
        W::LocalGet(length),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(new),
        cast(array),
        W::LocalGet(length),
        W::LocalGet(0),
        W::ArraySet(array),
        W::LocalGet(new),
        cast(array),
        W::LocalGet(length),
        W::I32Const(1),
        W::I32Add,
        if action {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::ArraySet(array),
        W::LocalGet(new),
        W::GlobalSet(settings.drivers),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

fn deregister<R: Read + Seek>(
    settings: Settings,
    array: u32,
    scope: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OLD: u32 = 1;
    const NEW: u32 = 2;
    const LENGTH: u32 = 3;
    const INDEX: u32 = 4;
    const AFTER: u32 = 5;
    const TEMP: u32 = 6;
    const FAILED: u32 = 7;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    registry_lock(settings, true, linker, code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    snapshot(settings, array, OLD, LENGTH, code);
    find(array, OLD, LENGTH, INDEX, code);
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Br(3),
        W::End,
    ]);
    visible(0, caller_loader(scope, linker), TEMP, FAILED, linker, code)?;
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::SecurityException, linker, code);
    code.push(W::End);
    item(array, OLD, INDEX, true, code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
    ]);
    let action = Builtin::by_name(ACTION).expect("DriverAction contract");
    code.extend([
        W::Call(virtual_call(action, "deregister", "()V", linker)?),
        W::End,
    ]);
    // The callback can change the registry before returning.
    snapshot(settings, array, OLD, LENGTH, code);
    find(array, OLD, LENGTH, INDEX, code);
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Br(3),
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(2),
        W::I32Sub,
        W::ArrayNewDefault(array),
        W::LocalTee(NEW),
        cast(array),
        W::I32Const(0),
        W::LocalGet(OLD),
        cast(array),
        W::I32Const(0),
        W::LocalGet(INDEX),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(NEW),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(OLD),
        cast(array),
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalTee(AFTER),
        W::LocalGet(LENGTH),
        W::LocalGet(AFTER),
        W::I32Sub,
    ]);
    // Array.copy expects the source index followed by the count.
    code.extend([
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(NEW),
        W::GlobalSet(settings.drivers),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(FAILED));
    registry_lock(settings, false, linker, code);
    code.extend([W::LocalGet(FAILED), W::Throw(TAG), W::End]);
    registry_lock(settings, false, linker, code);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn caller_loader<R: Read + Seek>(scope: u8, linker: &mut Linker<R>) -> W<'static> {
    if scope == 0 {
        W::RefNull(NULL_REF)
    } else {
        W::Call(linker.loader(scope))
    }
}

fn visible<R: Read + Seek>(
    driver: u32,
    load: W<'static>,
    mirror: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let get_name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let for_name = static_call(
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        linker,
    )?;
    code.push(W::Block(BlockType::Result(ValType::I32)));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(driver),
        W::Call(get_class),
        W::LocalTee(mirror),
        W::Call(get_name),
        W::I32Const(1),
        load,
        W::Call(for_name),
        W::LocalGet(mirror),
        W::RefEq,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let exception = linker.exception(Builtin::Exception);
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}

fn discover<R: Read + Seek>(
    settings: Settings,
    cursor: u32,
    configured: u32,
    tokenizer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let driver = linker
        .classes
        .load_builtin(Builtin::by_name(DRIVER).expect("Driver contract"));
    let load = static_call(
        Builtin::Services(services::Class::Loader),
        "load",
        "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
        linker,
    )?;
    let iterator = virtual_call(
        Builtin::Services(services::Class::Loader),
        "iterator",
        "()Ljava/util/Iterator;",
        linker,
    )?;
    let interface = Builtin::Collections(collections::Class::Iterator);
    let has_next = virtual_call(interface, "hasNext", "()Z", linker)?;
    let next = virtual_call(interface, "next", "()Ljava/lang/Object;", linker)?;
    code.extend([
        W::GlobalGet(settings.initialized),
        W::I32Const(2),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    registry_lock(settings, true, linker, code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::GlobalGet(settings.initialized),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::GlobalSet(settings.initialized),
    ]);
    read_configured(configured, linker, code)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::Call(linker.class_mirror(driver).1),
        W::Call(load),
        W::Call(iterator),
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(3),
        W::LocalGet(cursor),
        W::Call(next),
        W::Drop,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End]);
    load_configured(configured, tokenizer, linker, code)?;
    code.extend([
        W::I32Const(2),
        W::GlobalSet(settings.initialized),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(cursor),
        W::I32Const(0),
        W::GlobalSet(settings.initialized),
    ]);
    registry_lock(settings, false, linker, code);
    code.extend([W::LocalGet(cursor), W::Throw(TAG), W::End]);
    registry_lock(settings, false, linker, code);
    code.push(W::End);
    Ok(())
}

fn read_configured<R: Read + Seek>(
    configured: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let property = static_call(
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::Call(concat::word("jdbc.drivers", linker)),
        W::Call(property),
        W::LocalSet(configured),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    ignore_exception(configured, linker, code);
    code.extend([W::RefNull(NULL_REF), W::LocalSet(configured), W::End]);
    Ok(())
}

fn load_configured<R: Read + Seek>(
    configured: u32,
    tokenizer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let kind = Builtin::Collections(collections::Class::StringTokenizer);
    let (class, init) = construct(kind, "(Ljava/lang/String;Ljava/lang/String;)V", linker)?;
    let has_next = virtual_call(kind, "hasMoreTokens", "()Z", linker)?;
    let next = virtual_call(kind, "nextToken", "()Ljava/lang/String;", linker)?;
    let loader = static_call(
        Builtin::ClassLoader,
        "getSystemClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let for_name = static_call(
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        linker,
    )?;
    code.extend([
        W::LocalGet(configured),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(class),
        W::LocalTee(tokenizer),
        W::LocalGet(configured),
        W::Call(concat::word(":", linker)),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(tokenizer),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(tokenizer),
        W::Call(next),
        W::I32Const(1),
        W::Call(loader),
        W::Call(for_name),
        W::Drop,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    ignore_exception(configured, linker, code);
    code.extend([W::End, W::Br(0), W::End, W::End, W::End]);
    Ok(())
}

fn ignore_exception<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(Builtin::Exception);
    code.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
    ]);
}

fn enumerate<R: Read + Seek>(
    settings: Settings,
    array: u32,
    scope: u8,
    stream: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OLD: u32 = 0;
    const LIST_SLOT: u32 = 1;
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const CURRENT: u32 = 4;
    const MIRROR: u32 = 5;
    const FAILED: u32 = 6;
    discover(settings, OLD, MIRROR, FAILED, linker, code)?;
    snapshot(settings, array, OLD, LENGTH, code);
    let (list, init) = construct(LIST, "()V", linker)?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(LIST_SLOT),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    item(array, OLD, INDEX, false, code);
    code.push(W::LocalSet(CURRENT));
    visible(
        CURRENT,
        caller_loader(scope, linker),
        MIRROR,
        FAILED,
        linker,
        code,
    )?;
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(LIST_SLOT),
        W::LocalGet(CURRENT),
        W::Call(add),
        W::Drop,
        W::End,
    ]);
    advance(INDEX, code);
    code.extend([W::Br(0), W::End, W::End, W::LocalGet(LIST_SLOT)]);
    let map = if stream {
        virtual_call(
            Builtin::Collections(collections::Class::Collection),
            "stream",
            "()Ljava/util/stream/Stream;",
            linker,
        )?
    } else {
        static_call(
            Builtin::Collections(collections::Class::Collections),
            "enumeration",
            "(Ljava/util/Collection;)Ljava/util/Enumeration;",
            linker,
        )?
    };
    code.push(W::Call(map));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn select<R: Read + Seek>(
    operation: Operation,
    settings: Settings,
    array: u32,
    scope: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let first = operation.params();
    let old = first;
    let info = first + 1;
    let current = first + 2;
    let found = first + 3;
    let initial_error = first + 4;
    let failure = first + 5;
    let mirror = first + 6;
    let index = first + 7;
    let length = first + 8;
    let connect = matches!(operation, Operation::Connect(_));
    // DriverManager.getConnection uses the context loader for bootstrap
    // and platform callers (including JdbcRowSetImpl). Capture it before
    // invoking drivers, which can change the context during discovery.
    let context = first + 9;
    let loader = if connect
        && (scope == 0
            || (scope == crate::wasm::bytecode::resource::PLATFORM
                && linker.classes.target_release() >= 9))
    {
        code.extend([
            W::Call(linker.current_thread()),
            W::Call(virtual_call(
                Builtin::Thread,
                "getContextClassLoader",
                "()Ljava/lang/ClassLoader;",
                linker,
            )?),
            W::LocalSet(context),
        ]);
        W::LocalGet(context)
    } else {
        caller_loader(scope, linker)
    };
    if let Operation::Connect(count) = operation {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        sql_failure(
            W::Call(concat::word("The url cannot be null", linker)),
            found,
            linker,
            code,
        )?;
        code.push(W::End);
        if count == 2 {
            code.extend([W::LocalGet(1), W::LocalSet(info)]);
        } else {
            let (class, init) = construct(PROPERTIES, "()V", linker)?;
            code.extend([W::StructNewDefault(class), W::LocalTee(info), W::Call(init)]);
            if count == 3 {
                let set = virtual_call(
                    PROPERTIES,
                    "setProperty",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
                    linker,
                )?;
                for (argument, name) in [(1, "user"), (2, "password")] {
                    code.extend([
                        W::LocalGet(argument),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(info),
                        W::Call(concat::word(name, linker)),
                        W::LocalGet(argument),
                        W::Call(set),
                        W::Drop,
                        W::End,
                    ]);
                }
            }
        }
    }
    discover(settings, old, mirror, failure, linker, code)?;
    snapshot(settings, array, old, length, code);
    let driver = Builtin::by_name(DRIVER).expect("Driver contract");
    let call = if connect {
        virtual_call(
            driver,
            "connect",
            "(Ljava/lang/String;Ljava/util/Properties;)Ljava/sql/Connection;",
            linker,
        )?
    } else {
        virtual_call(driver, "acceptsURL", "(Ljava/lang/String;)Z", linker)?
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
    item(array, old, index, false, code);
    code.push(W::LocalSet(current));
    visible(current, loader, mirror, failure, linker, code)?;
    code.push(W::If(BlockType::Empty));
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(current), W::LocalGet(0)]);
    if connect {
        code.extend([
            W::LocalGet(info),
            W::Call(call),
            W::LocalTee(found),
            W::RefIsNull,
            W::I32Eqz,
        ]);
    } else {
        code.push(W::Call(call));
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(if connect { found } else { current }),
        W::Return,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let sql = linker.exception(Builtin::Sql(super::super::Class::Exception));
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(sql)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
    ]);
    if connect {
        code.extend([
            W::LocalGet(initial_error),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(failure),
            W::LocalSet(initial_error),
            W::End,
        ]);
    }
    code.extend([W::End, W::End]);
    advance(index, code);
    code.extend([W::Br(0), W::End, W::End]);
    if connect {
        code.extend([
            W::LocalGet(initial_error),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(initial_error),
            W::Throw(TAG),
            W::End,
            W::Call(concat::word("No suitable driver found for ", linker)),
            W::LocalGet(0),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(mirror),
        ]);
        sql_failure(W::LocalGet(mirror), found, linker, code)?;
    } else {
        sql_failure(
            W::Call(concat::word("No suitable driver", linker)),
            found,
            linker,
            code,
        )?;
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn sql_failure<R: Read + Seek>(
    message: W<'static>,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (class, init) = construct(
        Builtin::Sql(super::super::Class::Exception),
        "(Ljava/lang/String;Ljava/lang/String;)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(scratch),
        message,
        W::Call(concat::word("08001", linker)),
        W::Call(init),
        W::LocalGet(scratch),
        W::Throw(TAG),
    ]);
    Ok(())
}

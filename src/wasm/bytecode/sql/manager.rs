//! JDBC-wide logging, timeout, and driver registration.

pub(in crate::wasm::bytecode) mod drivers;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PRIVATE, PUBLIC, STATIC};

use super::super::{
    Value,
    classes::OBJECT,
    documents::virtual_call,
    exceptions,
    link::{Linker, NULL_REF},
    monitor,
};
use super::{Builtin, Class};

const PRINT_WRITER: Builtin = Builtin::Writer(super::super::writers::Class::PrintWriter);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Settings {
    timeout: u32,
    writer: u32,
    stream: u32,
    lock: u32,
    drivers: u32,
    initialized: u32,
    driver_lock: u32,
}

impl Settings {
    pub(in crate::wasm::bytecode) fn allocate<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        let writer = linker.classes.load_builtin(PRINT_WRITER);
        let stream = linker.classes.load_builtin(Builtin::PrintStream);
        Self {
            timeout: linker.builtin_global("java/sql/DriverManager/timeout", Value::Int),
            writer: linker.builtin_global("java/sql/DriverManager/writer", Value::Ref(writer)),
            stream: linker.builtin_global("java/sql/DriverManager/stream", Value::Ref(stream)),
            lock: linker.builtin_global("java/sql/DriverManager/lock", Value::Ref(OBJECT)),
            drivers: linker.builtin_global("java/sql/DriverManager/drivers", Value::Ref(OBJECT)),
            initialized: linker.builtin_global("java/sql/DriverManager/initialized", Value::Int),
            driver_lock: linker
                .builtin_global("java/sql/DriverManager/driver_lock", Value::Ref(OBJECT)),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Timeout(bool),
    Writer(bool),
    Stream(bool),
    Print,
    Drivers(drivers::Operation),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::DriverManager, "<init>", "()V") => Self::Constructor,
        (Class::DriverManager, "getLoginTimeout", "()I") => Self::Timeout(false),
        (Class::DriverManager, "setLoginTimeout", "(I)V") => Self::Timeout(true),
        (Class::DriverManager, "getLogWriter", "()Ljava/io/PrintWriter;") => Self::Writer(false),
        (Class::DriverManager, "setLogWriter", "(Ljava/io/PrintWriter;)V") => Self::Writer(true),
        (Class::DriverManager, "getLogStream", "()Ljava/io/PrintStream;") => Self::Stream(false),
        (Class::DriverManager, "setLogStream", "(Ljava/io/PrintStream;)V") => Self::Stream(true),
        (Class::DriverManager, "println", "(Ljava/lang/String;)V") => Self::Print,
        (Class::DriverManager, "registerDriver", "(Ljava/sql/Driver;)V") => Self::Drivers(drivers::Operation::Register(false)),
        (Class::DriverManager, "registerDriver", "(Ljava/sql/Driver;Ljava/sql/DriverAction;)V") => Self::Drivers(drivers::Operation::Register(true)),
        (Class::DriverManager, "deregisterDriver", "(Ljava/sql/Driver;)V") => Self::Drivers(drivers::Operation::Deregister),
        (Class::DriverManager, "getDrivers", "()Ljava/util/Enumeration;") => Self::Drivers(drivers::Operation::Enumerate(false)),
        (Class::DriverManager, "drivers", "()Ljava/util/stream/Stream;") => Self::Drivers(drivers::Operation::Enumerate(true)),
        (Class::DriverManager, "getDriver", "(Ljava/lang/String;)Ljava/sql/Driver;") => Self::Drivers(drivers::Operation::Find),
        (Class::DriverManager, "getConnection", "(Ljava/lang/String;)Ljava/sql/Connection;") => Self::Drivers(drivers::Operation::Connect(1)),
        (Class::DriverManager, "getConnection", "(Ljava/lang/String;Ljava/util/Properties;)Ljava/sql/Connection;") => Self::Drivers(drivers::Operation::Connect(2)),
        (Class::DriverManager, "getConnection", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/sql/Connection;") => Self::Drivers(drivers::Operation::Connect(3)),
    }

    pub(in crate::wasm::bytecode) fn signatures()
    -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(Class::DriverManager)
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Constructor) {
            PRIVATE
        } else {
            PUBLIC | STATIC
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Drivers(drivers::Operation::Enumerate(true))) {
            9
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Constructor) {
            return Ok(Vec::new());
        }
        let settings = linker.jdbc_settings();
        if matches!(self, Self::Writer(true) | Self::Stream(true)) {
            linker.publish_shared_object(0, code);
        }
        match self {
            Self::Constructor => unreachable!(),
            Self::Timeout(false) => code.push(W::GlobalGet(settings.timeout)),
            Self::Timeout(true) => code.extend([W::LocalGet(0), W::GlobalSet(settings.timeout)]),
            Self::Writer(false) => code.push(W::GlobalGet(settings.writer)),
            Self::Writer(true) => code.extend([
                W::LocalGet(0),
                W::GlobalSet(settings.writer),
                W::RefNull(NULL_REF),
                W::GlobalSet(settings.stream),
            ]),
            Self::Stream(false) => code.push(W::GlobalGet(settings.stream)),
            Self::Stream(true) => return set_log_stream(settings, owner, linker, code),
            Self::Print => return println(settings, linker, code),
            Self::Drivers(operation) => {
                return operation.emit(settings, linker.application_loader(), linker, code);
            }
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn driver_signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/sql/DriverManager", "getDrivers", "()Ljava/util/Enumeration;") => {
            Some("()Ljava/util/Enumeration<Ljava/sql/Driver;>;")
        }
        ("java/sql/DriverManager", "drivers", "()Ljava/util/stream/Stream;") => {
            Some("()Ljava/util/stream/Stream<Ljava/sql/Driver;>;")
        }
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != Class::DriverManager.name() {
        return None;
    }
    matches!(
        Method::operation(Class::DriverManager, name, descriptor),
        Some(Method::Drivers(
            drivers::Operation::Register(_)
                | drivers::Operation::Deregister
                | drivers::Operation::Find
                | drivers::Operation::Connect(_)
        ))
    )
    .then_some(&["java/sql/SQLException"])
}

fn set_log_stream<R: Read + Seek>(
    settings: Settings,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let writer = PRINT_WRITER;
    let class = linker.builtin_instance(writer);
    let target = MethodRef {
        class: writer.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/io/OutputStream;)V".into(),
    };
    let init = linker
        .construct(owner, &target, class, class)?
        .context("PrintWriter stream initializer")?;
    code.extend([
        W::LocalGet(0),
        W::GlobalSet(settings.stream),
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Result(exceptions::PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::StructNewDefault(class),
        W::LocalTee(1),
        W::LocalGet(0),
        W::Call(init),
        W::LocalGet(1),
        W::End,
        W::GlobalSet(settings.writer),
    ]);
    Ok(vec![exceptions::PAYLOAD])
}

fn println<R: Read + Seek>(
    settings: Settings,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const WRITER: u32 = 1;
    const CAUGHT: u32 = 2;
    let print = virtual_call(PRINT_WRITER, "println", "(Ljava/lang/String;)V", linker)?;
    let flush = virtual_call(PRINT_WRITER, "flush", "()V", linker)?;
    let enter = linker.monitor(monitor::Operation::Enter);
    let exit = linker.monitor(monitor::Operation::Exit);
    let object = linker.builtin_instance(Builtin::Object);
    code.extend([
        W::GlobalGet(settings.lock),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(object),
        W::GlobalSet(settings.lock),
        W::End,
        W::GlobalGet(settings.lock),
        W::Call(enter),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::GlobalGet(settings.writer),
        W::LocalTee(WRITER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(WRITER),
        W::LocalGet(0),
        W::Call(print),
        W::LocalGet(WRITER),
        W::Call(flush),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(CAUGHT),
        W::GlobalGet(settings.lock),
        W::Call(exit),
        W::LocalGet(CAUGHT),
        W::Throw(exceptions::TAG),
        W::End,
        W::GlobalGet(settings.lock),
        W::Call(exit),
    ]);
    Ok(vec![exceptions::PAYLOAD; 2])
}

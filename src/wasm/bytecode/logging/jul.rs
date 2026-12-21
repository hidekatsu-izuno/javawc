//! Logger, record, and handler operations for compiled archives.

mod configuration;
mod error_manager;
mod formatter;
pub(in crate::wasm::bytecode) mod handler;
pub(in crate::wasm::bytecode) mod logger;
mod manager;
mod record;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, INTERFACE, PUBLIC};
use crate::wasm::bytecode::{
    Body, collections, documents::field, exceptions::Builtin, link::Linker,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Logger,
    LogRecord,
    Handler,
    Filter,
    StreamHandler,
    ConsoleHandler,
    FileHandler,
    SocketHandler,
    Formatter,
    SimpleFormatter,
    XMLFormatter,
    MemoryHandler,
    ErrorManager,
    LogManager,
    LoggingPermission,
    LoggingMXBean,
}

impl Class {
    pub const ALL: [Self; 16] = [
        Self::Logger,
        Self::LogRecord,
        Self::Handler,
        Self::Filter,
        Self::StreamHandler,
        Self::ConsoleHandler,
        Self::FileHandler,
        Self::SocketHandler,
        Self::Formatter,
        Self::SimpleFormatter,
        Self::XMLFormatter,
        Self::MemoryHandler,
        Self::ErrorManager,
        Self::LogManager,
        Self::LoggingPermission,
        Self::LoggingMXBean,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Logger => "java/util/logging/Logger",
            Self::LogRecord => "java/util/logging/LogRecord",
            Self::Handler => "java/util/logging/Handler",
            Self::Filter => "java/util/logging/Filter",
            Self::StreamHandler => "java/util/logging/StreamHandler",
            Self::FileHandler => "java/util/logging/FileHandler",
            Self::SocketHandler => "java/util/logging/SocketHandler",
            Self::ConsoleHandler => "java/util/logging/ConsoleHandler",
            Self::Formatter => "java/util/logging/Formatter",
            Self::SimpleFormatter => "java/util/logging/SimpleFormatter",
            Self::XMLFormatter => "java/util/logging/XMLFormatter",
            Self::MemoryHandler => "java/util/logging/MemoryHandler",
            Self::ErrorManager => "java/util/logging/ErrorManager",
            Self::LoggingPermission => "java/util/logging/LoggingPermission",
            Self::LoggingMXBean => "java/util/logging/LoggingMXBean",
            Self::LogManager => "java/util/logging/LogManager",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::LoggingPermission => Builtin::SecurityDomain(
                crate::wasm::bytecode::security_domain::Class::BasicPermission,
            ),
            Self::ConsoleHandler | Self::FileHandler | Self::SocketHandler => {
                Builtin::Logging(Self::StreamHandler)
            }
            Self::StreamHandler | Self::MemoryHandler => Builtin::Logging(Self::Handler),
            Self::SimpleFormatter | Self::XMLFormatter => Builtin::Logging(Self::Formatter),
            _ => Builtin::Object,
        }
    }

    pub fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Filter | Self::LoggingMXBean => ABSTRACT | INTERFACE,
                Self::LoggingPermission => crate::java::classfile::FINAL,
                Self::Handler | Self::Formatter => ABSTRACT,
                _ => 0,
            }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Logger => logger::FIELDS,
            Self::LogRecord => record::FIELDS,
            Self::Handler => handler::FIELDS,
            Self::StreamHandler => handler::STREAM_FIELDS,
            Self::FileHandler => handler::FILE_FIELDS,
            Self::SocketHandler => handler::SOCKET_FIELDS,
            Self::MemoryHandler => handler::MEMORY_FIELDS,
            Self::SimpleFormatter => &[crate::wasm::bytecode::exceptions::PAYLOAD],
            Self::ErrorManager => error_manager::FIELDS,
            Self::LogManager => manager::FIELDS,
            _ => &[],
        }
    }
}

const STRING: &str = "()Ljava/lang/String;";
const LEVEL: &str = "()Ljava/util/logging/Level;";
const BUNDLE: &str = "()Ljava/util/ResourceBundle;";
const FILTER: &str = "()Ljava/util/logging/Filter;";
const GET_RECORD: &str = "(Ljava/util/logging/LogRecord;)Z";
const PUT_FILTER: &str = "(Ljava/util/logging/Filter;)V";
const PUT_LEVEL: &str = "(Ljava/util/logging/Level;)V";
const PUT_RECORD: &str = "(Ljava/util/logging/LogRecord;)V";
const RESOURCE_BUNDLE: Builtin = Builtin::Collections(collections::Class::ResourceBundle);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Logger(logger::Method),
    Record(record::Method),
    Handler(handler::Method),
    Formatter(formatter::Method),
    ErrorManager(error_manager::Method),
    Manager(manager::Method),
}

impl Operation {
    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        match class {
            Class::Logger => logger::Method::find(name, descriptor).map(Self::Logger),
            Class::LogRecord => record::Method::find(name, descriptor).map(Self::Record),
            Class::Formatter => {
                formatter::Method::operation(class, name, descriptor).map(Self::Formatter)
            }
            Class::ErrorManager => {
                error_manager::Method::operation(class, name, descriptor).map(Self::ErrorManager)
            }
            Class::LogManager | Class::LoggingMXBean | Class::LoggingPermission => {
                manager::Method::operation(class, name, descriptor).map(Self::Manager)
            }
            _ => handler::Method::find(class, name, descriptor).map(Self::Handler),
        }
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        (class == Class::Logger)
            .then(logger::Method::signatures)
            .into_iter()
            .flatten()
            .chain(
                (class == Class::LogRecord)
                    .then(record::Method::signatures)
                    .into_iter()
                    .flatten(),
            )
            .chain(handler::Method::signatures(class))
            .chain(formatter::Method::operation_signatures(class))
            .chain(error_manager::Method::operation_signatures(class))
            .chain(manager::Method::operation_signatures(class))
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Handler(method) => method.since(),
            Self::Record(method) => method.since(),
            Self::Manager(method) => method.since(),
            Self::Logger(method) => method.since(),
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Logger(method) => method.access(),
            Self::Record(_) => PUBLIC,
            Self::Handler(method) => method.access(),
            Self::Formatter(method) => method.access(),
            Self::ErrorManager(method) => method.access(),
            Self::Manager(method) => method.access(),
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Logger(method) => method.emit(class, linker, &mut code)?,
            Self::Record(method) => method.emit(class, linker, &mut code)?,
            Self::Handler(method) => method.emit(class, linker, &mut code)?,
            Self::Formatter(method) => method.emit(class, linker, &mut code)?,
            Self::ErrorManager(method) => method.emit(class, linker, &mut code)?,
            Self::Manager(method) => method.emit(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn put(
    class: u32,
    object: u32,
    index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(object),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}

pub(in crate::wasm::bytecode) fn level_constant<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let slot = linker.object_constant(Builtin::LoggingLevel, name);
    code.extend([
        W::Call(linker.initialize(slot.owner)),
        W::GlobalGet(slot.index),
    ]);
}

fn level_number<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let level = linker.classes.load_builtin(Builtin::LoggingLevel);
    field(level, super::VALUE, local, code);
}

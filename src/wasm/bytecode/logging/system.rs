//! System.Logger and its default JUL-backed provider.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{
    ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC, VARARGS,
};
use crate::wasm::bytecode::{
    Body, Value, collections,
    concat::word,
    documents::{field, nonnull, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    resource,
};

use super::jul::{self, logger::LOGGER};

const WRAPPED: u32 = 0;
const LOCAL_BUNDLE: u32 = 1;
const ENUM_NAME: u32 = 0;
const ORDINAL: u32 = 1;
const STRING: &str = "()Ljava/lang/String;";
const RECORD: Builtin = Builtin::Logging(jul::Class::LogRecord);
const BUNDLE: Builtin = Builtin::Collections(collections::Class::ResourceBundle);
const SYSTEM_LEVEL: &str = "(Ljava/lang/System$Logger$Level;)Z";
const JUL_LEVEL: &str = "(Ljava/util/logging/Level;)Z";
const FIND_LOGGER: &str = "(Ljava/lang/String;Ljava/lang/Module;)Ljava/lang/System$Logger;";
const SYSTEM_FACTORY: &str = "(Ljava/lang/String;)Ljava/lang/System$Logger;";
const LOCALIZED_FACTORY: &str =
    "(Ljava/lang/String;Ljava/util/ResourceBundle;)Ljava/lang/System$Logger;";
const TEXT: &str = "(Ljava/lang/System$Logger$Level;Ljava/lang/String;)V";
const SUPPLY: &str = "(Ljava/lang/System$Logger$Level;Ljava/util/function/Supplier;)V";
const OBJECT: &str = "(Ljava/lang/System$Logger$Level;Ljava/lang/Object;)V";
const THROWN: &str = "(Ljava/lang/System$Logger$Level;Ljava/lang/String;Ljava/lang/Throwable;)V";
const SUPPLY_THROWN: &str =
    "(Ljava/lang/System$Logger$Level;Ljava/util/function/Supplier;Ljava/lang/Throwable;)V";
const PARAMETERS: &str = "(Ljava/lang/System$Logger$Level;Ljava/lang/String;[Ljava/lang/Object;)V";
const BUNDLE_THROWN: &str = "(Ljava/lang/System$Logger$Level;Ljava/util/ResourceBundle;Ljava/lang/String;Ljava/lang/Throwable;)V";
const BUNDLE_PARAMETERS: &str = "(Ljava/lang/System$Logger$Level;Ljava/util/ResourceBundle;Ljava/lang/String;[Ljava/lang/Object;)V";

pub(in crate::wasm::bytecode) const LEVELS: &[&str] =
    &["ALL", "TRACE", "DEBUG", "INFO", "WARNING", "ERROR", "OFF"];
const JUL_LEVELS: &[&str] = &["ALL", "FINER", "FINE", "INFO", "WARNING", "SEVERE", "OFF"];
const SEVERITIES: [i32; 7] = [i32::MIN, 400, 500, 800, 900, 1000, i32::MAX];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Finder,
    Provider,
    Logger,
    Level,
    Jul,
    Localized,
}

use Class::*;

impl Class {
    pub const ALL: [Self; 6] = [Logger, Level, Jul, Localized, Finder, Provider];

    pub const fn builtin(self) -> Builtin {
        Builtin::SystemLogging(self)
    }

    pub fn name(self) -> &'static str {
        match self {
            Finder => "java/lang/System$LoggerFinder",
            Provider => "sun/util/logging/internal/LoggingProviderImpl",
            Logger => "java/lang/System$Logger",
            Level => "java/lang/System$Logger$Level",
            Jul => "sun/util/logging/internal/LoggingProviderImpl$JULWrapper",
            Localized => "jdk/internal/logger/LocalizedLoggerWrapper",
        }
    }

    pub fn parent(self) -> Builtin {
        if self == Provider {
            Finder.builtin()
        } else if self == Level {
            Builtin::Enum
        } else {
            Builtin::Object
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Finder => PUBLIC | STATIC | ABSTRACT,
            Provider => PUBLIC | FINAL,
            Logger => PUBLIC | STATIC | INTERFACE | ABSTRACT,
            Level => PUBLIC | STATIC | FINAL | ENUM,
            Jul => FINAL,
            Localized => PUBLIC,
        }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        match self {
            Jul | Localized => vec![Logger.builtin()],
            _ => Vec::new(),
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Jul => &[PAYLOAD],
            Localized => &[PAYLOAD, PAYLOAD],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Message {
    Text,
    Supplier,
    Object,
    Thrown,
    SupplierThrown,
    Parameters,
    BundleThrown,
    BundleParameters,
}

use Message::*;

impl Message {
    fn lazy(self) -> bool {
        matches!(self, Supplier | SupplierThrown | Object)
    }

    fn thrown(self) -> bool {
        matches!(self, Thrown | SupplierThrown | BundleThrown)
    }

    fn bundle(self) -> bool {
        matches!(self, BundleThrown | BundleParameters)
    }

    fn params(self) -> u32 {
        match self {
            Text | Supplier | Object => 3,
            Thrown | SupplierThrown | Parameters => 4,
            BundleThrown | BundleParameters => 5,
        }
    }

    fn jul_signature(self) -> &'static str {
        match self {
            Text | Object => "(Ljava/util/logging/Level;Ljava/lang/String;)V",
            Supplier => "(Ljava/util/logging/Level;Ljava/util/function/Supplier;)V",
            Thrown => "(Ljava/util/logging/Level;Ljava/lang/String;Ljava/lang/Throwable;)V",
            SupplierThrown => {
                "(Ljava/util/logging/Level;Ljava/lang/Throwable;Ljava/util/function/Supplier;)V"
            }
            Parameters => "(Ljava/util/logging/Level;Ljava/lang/String;[Ljava/lang/Object;)V",
            BundleThrown | BundleParameters => unreachable!("explicit bundle uses a log record"),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    FinderInit,
    Find,
    FindLocalized,
    ProviderLogger,
    Factory(bool),
    Abstract(bool),
    Name,
    Loggable,
    Log(Message),
    Values,
    ByName,
    LevelName,
    Severity,
    Equals,
    Hash,
}

pub(in crate::wasm::bytecode) const FACTORIES: &[(&str, &str)] = &[
    ("getLogger", SYSTEM_FACTORY),
    ("getLogger", LOCALIZED_FACTORY),
];

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, desc => Self;
        (Finder, "<init>", "()V") => Self::FinderInit,
        (Finder, "getLoggerFinder", "()Ljava/lang/System$LoggerFinder;") => Self::Find,
        (Finder, "getLogger", FIND_LOGGER) => Self::Abstract(false),
        (Provider, "getLogger", FIND_LOGGER) => Self::ProviderLogger,
        (Finder, "getLocalizedLogger", "(Ljava/lang/String;Ljava/util/ResourceBundle;Ljava/lang/Module;)Ljava/lang/System$Logger;") => Self::FindLocalized,
        (Logger, "getName", STRING) => Self::Abstract(false),
        (Jul | Localized, "getName", STRING) => Self::Name,
        (Logger, "isLoggable", SYSTEM_LEVEL) => Self::Abstract(false),
        (Jul | Localized, "isLoggable", SYSTEM_LEVEL) => Self::Loggable,
        (Logger | Jul | Localized, "log", TEXT) => Self::Log(Text),
        (Logger | Jul | Localized, "log", SUPPLY) => Self::Log(Supplier),
        (Logger | Jul | Localized, "log", OBJECT) => Self::Log(Object),
        (Logger | Jul | Localized, "log", THROWN) => Self::Log(Thrown),
        (Logger | Jul | Localized, "log", SUPPLY_THROWN) => Self::Log(SupplierThrown),
        (Logger | Jul | Localized, "log", PARAMETERS) => Self::Log(Parameters),
        (Logger, "log", BUNDLE_THROWN) => Self::Abstract(false),
        (Logger, "log", BUNDLE_PARAMETERS) => Self::Abstract(true),
        (Jul | Localized, "log", BUNDLE_THROWN) => Self::Log(BundleThrown),
        (Jul | Localized, "log", BUNDLE_PARAMETERS) => Self::Log(BundleParameters),
        (Level, "values", "()[Ljava/lang/System$Logger$Level;") => Self::Values,
        (Level, "valueOf", "(Ljava/lang/String;)Ljava/lang/System$Logger$Level;") => Self::ByName,
        (Level, "getName", STRING) => Self::LevelName,
        (Level, "getSeverity", "()I") => Self::Severity,
        (Jul, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Jul, "hashCode", "()I") => Self::Hash,
    }

    pub fn factory(name: &str, descriptor: &str) -> Option<Self> {
        match (name, descriptor) {
            ("getLogger", SYSTEM_FACTORY) => Some(Self::Factory(false)),
            ("getLogger", LOCALIZED_FACTORY) => Some(Self::Factory(true)),
            _ => None,
        }
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub fn access(self) -> u16 {
        if matches!(self, Self::FinderInit) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::Find | Self::Factory(_) | Self::Values | Self::ByName => STATIC,
                Self::Abstract(varargs) => ABSTRACT | if varargs { VARARGS } else { 0 },
                Self::LevelName | Self::Severity => FINAL,
                Self::Log(Parameters | BundleParameters) => VARARGS,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::FinderInit => Vec::new(),
            Self::Find => {
                let provider = linker.builtin_instance(Provider.builtin());
                let global = linker.builtin_global(
                    "java/lang/System$LoggerFinder/provider",
                    Value::Ref(provider),
                );
                return Ok(resource::singleton(provider, global, []));
            }
            Self::FindLocalized => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        Finder.builtin(),
                        "getLogger",
                        FIND_LOGGER,
                        linker,
                    )?),
                    W::LocalGet(2),
                    W::StructNew(linker.builtin_instance(Localized.builtin())),
                ]);
                Vec::new()
            }
            Self::Factory(_) | Self::ProviderLogger => {
                let bundle = matches!(self, Self::Factory(true));
                let name = u32::from(matches!(self, Self::ProviderLogger));
                nonnull(name, linker, &mut code);
                if name == 1 {
                    nonnull(2, linker, &mut code);
                }
                if bundle {
                    nonnull(1, linker, &mut code);
                }
                let get = static_call(
                    class,
                    LOGGER,
                    "getLogger",
                    "(Ljava/lang/String;)Ljava/util/logging/Logger;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(name),
                    W::Call(get),
                    W::StructNew(linker.builtin_instance(Jul.builtin())),
                ]);
                if bundle {
                    code.extend([
                        W::LocalGet(1),
                        W::StructNew(linker.builtin_instance(Localized.builtin())),
                    ]);
                }
                Vec::new()
            }
            Self::Abstract(_) => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Name | Self::Hash => {
                let (name, descriptor) = if matches!(self, Self::Name) {
                    ("getName", STRING)
                } else {
                    ("hashCode", "()I")
                };
                field(class, WRAPPED, 0, &mut code);
                let delegate = if linker.classes.builtin(class) == Some(Localized.builtin()) {
                    Logger.builtin()
                } else {
                    LOGGER
                };
                code.push(W::Call(virtual_call(delegate, name, descriptor, linker)?));
                Vec::new()
            }
            Self::Loggable if linker.classes.builtin(class) == Some(Localized.builtin()) => {
                field(class, WRAPPED, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Logger.builtin(),
                        "isLoggable",
                        SYSTEM_LEVEL,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::Loggable => {
                field(class, WRAPPED, 0, &mut code);
                mapped(1, 2, linker, &mut code);
                code.push(W::Call(virtual_call(
                    LOGGER,
                    "isLoggable",
                    JUL_LEVEL,
                    linker,
                )?));
                vec![ValType::I32]
            }
            Self::Log(message) => match linker.classes.builtin(class) {
                Some(Builtin::SystemLogging(Logger)) => {
                    default_log(class, message, linker, &mut code)?
                }
                Some(Builtin::SystemLogging(Localized)) => {
                    localized_log(class, message, linker, &mut code)?;
                    Vec::new()
                }
                Some(Builtin::SystemLogging(Jul)) => jul_log(class, message, linker, &mut code)?,
                _ => unreachable!("System.Logger log owner"),
            },
            Self::LevelName => {
                field(class, ENUM_NAME, 0, &mut code);
                Vec::new()
            }
            Self::Severity => {
                field(class, ORDINAL, 0, &mut code);
                code.push(W::LocalSet(1));
                indexed(1, ValType::I32, &mut code, |index, code| {
                    code.push(W::I32Const(SEVERITIES[index]))
                });
                vec![ValType::I32]
            }
            Self::Values => {
                enums::values(Level.builtin(), linker, &mut code)?;
                Vec::new()
            }
            Self::ByName => {
                enums::value_of(Level.builtin(), linker, &mut code);
                Vec::new()
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, WRAPPED, 0, &mut code);
                field(class, WRAPPED, 1, &mut code);
                code.extend([W::RefEq, W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn indexed(
    local: u32,
    result: ValType,
    code: &mut Vec<W<'static>>,
    mut value: impl FnMut(usize, &mut Vec<W<'static>>),
) {
    code.push(W::Block(BlockType::Result(result)));
    for index in 0..LEVELS.len() {
        code.extend([
            W::LocalGet(local),
            W::I32Const(index as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        value(index, code);
        code.extend([W::Br(1), W::End]);
    }
    code.extend([W::Unreachable, W::End]);
}

fn mapped<R: Read + Seek>(
    local: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release >= 17 {
        let parameter = if release == 17 {
            "<parameter1>"
        } else {
            "level"
        };
        let detail = word(
            &format!(
                "Cannot invoke \"java.util.logging.Level.intValue()\" because \"{parameter}\" is null"
            ),
            linker,
        );
        code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(detail),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(local, linker, code);
    }
    let level = linker.classes.load_builtin(Level.builtin());
    field(level, ORDINAL, local, code);
    code.push(W::LocalSet(scratch));
    indexed(scratch, PAYLOAD, code, |index, code| {
        let slot = linker.object_constant(Builtin::LoggingLevel, JUL_LEVELS[index]);
        code.extend([
            W::Call(linker.initialize(slot.owner)),
            W::GlobalGet(slot.index),
        ]);
    });
}

fn default_log<R: Read + Seek>(
    class: u32,
    message: Message,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if message.lazy() {
        nonnull(2, linker, code);
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                Logger.builtin(),
                "isLoggable",
                SYSTEM_LEVEL,
                linker,
            )?),
        ]);
        return_if_disabled(code);
    }
    code.extend([W::LocalGet(0), W::LocalGet(1), W::RefNull(NULL_REF)]);
    text(class, message, message.params(), linker, code)?;
    code.push(if matches!(message, Parameters | Thrown | SupplierThrown) {
        W::LocalGet(3)
    } else {
        W::RefNull(NULL_REF)
    });
    let descriptor = if message.thrown() {
        BUNDLE_THROWN
    } else {
        BUNDLE_PARAMETERS
    };
    code.push(W::Call(virtual_call(
        Logger.builtin(),
        "log",
        descriptor,
        linker,
    )?));
    Ok(vec![PAYLOAD])
}

// Localized loggers must delegate to the actual Logger provided by the
// finder. A custom provider need not have a java.util.logging.Logger.
fn localized_log<R: Read + Seek>(
    class: u32,
    message: Message,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, WRAPPED, 0, code);
    code.push(W::LocalGet(1));
    let descriptor = match message {
        Text | Parameters | Thrown => {
            field(class, LOCAL_BUNDLE, 0, code);
            code.push(W::LocalGet(2));
            code.push(if matches!(message, Text) {
                W::RefNull(NULL_REF)
            } else {
                W::LocalGet(3)
            });
            if matches!(message, Thrown) {
                BUNDLE_THROWN
            } else {
                BUNDLE_PARAMETERS
            }
        }
        other => {
            code.extend((2..other.params()).map(W::LocalGet));
            match other {
                Object => OBJECT,
                Supplier => SUPPLY,
                SupplierThrown => SUPPLY_THROWN,
                BundleThrown => BUNDLE_THROWN,
                BundleParameters => BUNDLE_PARAMETERS,
                _ => unreachable!(),
            }
        }
    };
    code.push(W::Call(virtual_call(
        Logger.builtin(),
        "log",
        descriptor,
        linker,
    )?));
    Ok(())
}

fn jul_log<R: Read + Seek>(
    class: u32,
    message: Message,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if message.lazy() {
        nonnull(2, linker, code);
    }
    let level = message.params();
    mapped(1, level + 1, linker, code);
    code.push(W::LocalSet(level));
    if message.bundle() {
        return log_record(class, message, level, linker, code);
    }
    if matches!(message, Object) {
        field(class, WRAPPED, 0, code);
        code.extend([
            W::LocalGet(level),
            W::Call(virtual_call(LOGGER, "isLoggable", JUL_LEVEL, linker)?),
        ]);
        return_if_disabled(code);
    }
    field(class, WRAPPED, 0, code);
    code.push(W::LocalGet(level));
    if matches!(message, SupplierThrown) {
        code.push(W::LocalGet(3));
    }
    if matches!(message, Object) {
        text(class, message, 0, linker, code)?;
    } else {
        code.push(W::LocalGet(2));
    }
    if matches!(message, Thrown | Parameters) {
        code.push(W::LocalGet(3));
    }
    code.push(W::Call(virtual_call(
        LOGGER,
        "log",
        message.jul_signature(),
        linker,
    )?));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn log_record<R: Read + Seek>(
    class: u32,
    message: Message,
    level: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let record = level + 2;
    let bundle = record + 1;
    field(class, WRAPPED, 0, code);
    code.extend([
        W::LocalGet(level),
        W::Call(virtual_call(LOGGER, "isLoggable", JUL_LEVEL, linker)?),
    ]);
    return_if_disabled(code);
    let owner = linker.builtin_instance(RECORD);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: RECORD.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/logging/Level;Ljava/lang/String;)V".into(),
            },
            owner,
            owner,
        )?
        .expect("LogRecord constructor");
    code.extend([
        W::StructNewDefault(owner),
        W::LocalTee(record),
        W::LocalGet(level),
        W::LocalGet(3),
        W::Call(init),
    ]);
    code.push(W::LocalGet(record));
    field(class, WRAPPED, 0, code);
    code.extend([
        W::Call(virtual_call(LOGGER, "getName", STRING, linker)?),
        W::Call(virtual_call(
            RECORD,
            "setLoggerName",
            "(Ljava/lang/String;)V",
            linker,
        )?),
    ]);
    code.push(W::LocalGet(2));
    code.extend([
        W::LocalTee(bundle),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(record),
        W::LocalGet(bundle),
    ]);
    code.push(W::Call(virtual_call(
        RECORD,
        "setResourceBundle",
        "(Ljava/util/ResourceBundle;)V",
        linker,
    )?));
    code.extend([
        W::LocalGet(record),
        W::LocalGet(bundle),
        W::Call(virtual_call(BUNDLE, "getBaseBundleName", STRING, linker)?),
        W::Call(virtual_call(
            RECORD,
            "setResourceBundleName",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::End,
    ]);
    if !matches!(message, Text) {
        let (name, descriptor) = if message.thrown() {
            ("setThrown", "(Ljava/lang/Throwable;)V")
        } else {
            ("setParameters", "([Ljava/lang/Object;)V")
        };
        code.extend([
            W::LocalGet(record),
            W::LocalGet(4),
            W::Call(virtual_call(RECORD, name, descriptor, linker)?),
        ]);
    }
    field(class, WRAPPED, 0, code);
    code.extend([
        W::LocalGet(record),
        W::Call(virtual_call(
            LOGGER,
            "log",
            "(Ljava/util/logging/LogRecord;)V",
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn text<R: Read + Seek>(
    class: u32,
    message: Message,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(2));
    match message {
        Object => code.push(W::Call(virtual_call(
            Builtin::Object,
            "toString",
            STRING,
            linker,
        )?)),
        Supplier | SupplierThrown => {
            let get = MethodRef {
                class: "java/util/function/Supplier".into(),
                name: "get".into(),
                descriptor: "()Ljava/lang/Object;".into(),
            };
            code.push(W::Call(linker.virtual_call(class, &get, true)?.0));
            let string = linker.classes.load_builtin(Builtin::String);
            linker.checked_cast(string, scratch, code);
        }
        _ => {}
    }
    Ok(())
}

fn return_if_disabled(code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::Return, W::End]);
}

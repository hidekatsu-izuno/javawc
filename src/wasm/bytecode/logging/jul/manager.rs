//! LogManager property configuration backed by Java Properties.

use wasm_encoder::BlockType;

use crate::java::classfile::{MethodRef, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Value,
    collections::Class as Collection,
    concat::word,
    documents::{field, virtual_call},
    exceptions::{self, PAYLOAD},
    monitor,
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, put};

const OWNER: Builtin = Builtin::Logging(Class::LogManager);
const PROPERTIES: Builtin = Builtin::Collections(Collection::Properties);
const MANAGER: &str = "()Ljava/util/logging/LogManager;";
const STRING_PROPERTY: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const STREAM_CONFIG: &str = "(Ljava/io/InputStream;)V";
const CONFIG: u32 = 0;
const GLOBAL_MANAGER: u32 = 1;
const CONFIGURATION_LOCK: u32 = 2;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD];

const DEFAULTS: &[(&str, &str)] = &[
    ("handlers", "java.util.logging.ConsoleHandler"),
    (".level", "INFO"),
    ("java.util.logging.FileHandler.pattern", "%h/java%u.log"),
    ("java.util.logging.FileHandler.limit", "50000"),
    ("java.util.logging.FileHandler.count", "1"),
    ("java.util.logging.FileHandler.maxLocks", "100"),
    (
        "java.util.logging.FileHandler.formatter",
        "java.util.logging.XMLFormatter",
    ),
    ("java.util.logging.ConsoleHandler.level", "INFO"),
    (
        "java.util.logging.ConsoleHandler.formatter",
        "java.util.logging.SimpleFormatter",
    ),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Global,
    CheckAccess,
    Property,
    ReadProperties,
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::LogManager, "<init>", "()V") => Self::Init,
        (Class::LogManager, "getLogManager", MANAGER) => Self::Global,
        (Class::LogManager, "checkAccess", "()V") => Self::CheckAccess,
        (Class::LogManager, "getProperty", STRING_PROPERTY) => Self::Property,
        (Class::LogManager, "readConfiguration", STREAM_CONFIG) => Self::ReadProperties,
        (Class::LogManager, "reset", "()V") => Self::Reset,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Global => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                allocate_properties(class, 1, linker, code)?;
                put(class, 0, CONFIG, [W::LocalGet(1)], code);
                put(class, 0, CONFIGURATION_LOCK, [new_lock(linker)], code);
                Ok(vec![PAYLOAD])
            }
            Self::Global => global(class, linker, code),
            Self::CheckAccess => Ok(vec![]),
            Self::Property => {
                field(class, CONFIG, 0, code);
                let get = virtual_call(PROPERTIES, "getProperty", STRING_PROPERTY, linker)?;
                code.extend([W::LocalGet(1), W::Call(get)]);
                Ok(vec![])
            }
            Self::ReadProperties => {
                let monitor =
                    (linker.classes.target_release() >= 11).then(|| lock(class, linker, code));
                allocate_properties(class, 2, linker, code)?;
                let load = virtual_call(PROPERTIES, "load", STREAM_CONFIG, linker)?;
                code.extend([W::LocalGet(2), W::LocalGet(1), W::Call(load)]);
                put(class, 0, CONFIG, [W::LocalGet(2)], code);
                if let Some(monitor) = monitor {
                    unlock(class, monitor, 2, code);
                }
                Ok(vec![PAYLOAD])
            }
            Self::Reset => reset(class, linker, code),
        }
    }
}

fn global<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let instance = linker.builtin_instance(OWNER);
    let global =
        linker.builtin_global("java/util/logging/LogManager/manager", Value::Ref(instance));
    code.extend([W::GlobalGet(global), W::RefIsNull, W::If(BlockType::Empty)]);
    allocate_properties(class, 0, linker, code)?;
    let property = virtual_call(
        PROPERTIES,
        "setProperty",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
        linker,
    )?;
    for (key, value) in DEFAULTS {
        code.extend([
            W::LocalGet(0),
            W::Call(word(key, linker)),
            W::Call(word(value, linker)),
            W::Call(property),
            W::Drop,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::I32Const(1),
        new_lock(linker),
        W::StructNew(instance),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
    ]);
    Ok(vec![PAYLOAD])
}

fn new_lock<R: Read + Seek>(linker: &mut Linker<R>) -> W<'static> {
    W::StructNewDefault(linker.classes.load_builtin(Builtin::Object))
}

fn reset<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let modern = linker.classes.target_release() >= 11;
    let monitor = modern.then(|| lock(class, linker, code));
    allocate_properties(class, 1, linker, code)?;
    if !modern {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.monitor(monitor::Operation::Enter)),
        ]);
    }
    put(class, 0, CONFIG, [W::LocalGet(1)], code);
    if !modern {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.monitor(monitor::Operation::Exit)),
        ]);
    }
    field(class, GLOBAL_MANAGER, 0, code);
    code.push(W::If(BlockType::Empty));
    let mut locals = vec![PAYLOAD];
    locals.extend(super::logger::reset_registered(linker, code)?);
    code.push(W::End);
    if let Some(monitor) = monitor {
        unlock(class, monitor, 1, code);
    }
    Ok(locals)
}

fn lock<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> u32 {
    field(class, CONFIGURATION_LOCK, 0, code);
    code.push(W::Call(linker.monitor(monitor::Operation::Enter)));
    exceptions::open_catch(code);
    linker.monitor(monitor::Operation::Exit)
}

fn unlock(class: u32, monitor_exit: u32, exception: u32, code: &mut Vec<W<'static>>) {
    field(class, CONFIGURATION_LOCK, 0, code);
    code.extend([W::Call(monitor_exit), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(exception));
    field(class, CONFIGURATION_LOCK, 0, code);
    code.extend([
        W::Call(monitor_exit),
        W::LocalGet(exception),
        W::Throw(exceptions::TAG),
    ]);
}

fn allocate_properties<R: Read + Seek>(
    caller: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(PROPERTIES);
    let target = MethodRef {
        class: PROPERTIES.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = linker
        .construct(caller, &target, class, class)?
        .expect("Properties constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(scratch),
        W::Call(init),
    ]);
    Ok(())
}

//! Platform logging management over the deployment's JUL registry.

use super::*;
use crate::wasm::bytecode::{documents::nonnull, exceptions, logging::jul::logger};

const NAME_QUERY: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const LEVEL_QUERY: &str = "(Ljava/lang/String;)Ljava/util/logging/Level;";
const LEVEL_SET: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const PLATFORM_LOOKUP: &str = "(Ljava/lang/Class;)Ljava/lang/management/PlatformManagedObject;";
const LOGGING_BEAN: Builtin = Builtin::Language(LanguageClass::Management(PlatformLoggingBean));

const SINGLETONS: &[(Class, &str, &str)] = &[
    (
        ClassLoadingContract,
        "getClassLoadingMXBean",
        "()Ljava/lang/management/ClassLoadingMXBean;",
    ),
    (
        CompilationContract,
        "getCompilationMXBean",
        "()Ljava/lang/management/CompilationMXBean;",
    ),
    (
        MemoryContract,
        "getMemoryMXBean",
        "()Ljava/lang/management/MemoryMXBean;",
    ),
    (Standard, "getOperatingSystemMXBean", BEAN_TYPE),
    (Extended, "getOperatingSystemMXBean", BEAN_TYPE),
    (
        RuntimeContract,
        "getRuntimeMXBean",
        "()Ljava/lang/management/RuntimeMXBean;",
    ),
    (
        ThreadContract,
        "getThreadMXBean",
        "()Ljava/lang/management/ThreadMXBean;",
    ),
];
const GROUPS: &[(Class, &str)] = &[
    (MemoryManager, "getMemoryManagerMXBeans"),
    (Collector, "getGarbageCollectorMXBeans"),
    (MemoryPoolContract, "getMemoryPoolMXBeans"),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Lookup,
    LookupAll,
    Proxy,
    Connected(bool),
    Interfaces,
    Abstract,
    Names,
    Query { parent: bool },
    SetLevel,
    ObjectName,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Factory, "getPlatformMXBean", "(Ljavax/management/MBeanServerConnection;Ljava/lang/Class;)Ljava/lang/management/PlatformManagedObject;") => Self::Connected(false),
        (Factory, "getPlatformMXBeans", "(Ljavax/management/MBeanServerConnection;Ljava/lang/Class;)Ljava/util/List;") => Self::Connected(true),
        (Factory, "newPlatformMXBeanProxy", "(Ljavax/management/MBeanServerConnection;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;") => Self::Proxy,
        (Factory, "getPlatformManagementInterfaces", "()Ljava/util/Set;") => Self::Interfaces,
        (Factory, "getPlatformMXBeans", "(Ljava/lang/Class;)Ljava/util/List;") => Self::LookupAll,
        (Factory, "getPlatformMXBean", PLATFORM_LOOKUP) => Self::Lookup,
        (PlatformLoggingContract, "getLoggerNames", BEANS) => Self::Abstract,
        (PlatformLoggingContract, "getLoggerLevel" | "getParentLoggerName", NAME_QUERY) => Self::Abstract,
        (PlatformLoggingContract, "setLoggerLevel", LEVEL_SET) => Self::Abstract,
        (PlatformLoggingBean, "getLoggerNames", BEANS) => Self::Names,
        (PlatformLoggingBean, "getLoggerLevel" | "getParentLoggerName", NAME_QUERY) =>
            Self::Query { parent: name == "getParentLoggerName" },
        (PlatformLoggingBean, "setLoggerLevel", LEVEL_SET) => Self::SetLevel,
        (PlatformLoggingBean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Lookup
                | Self::LookupAll
                | Self::Interfaces
                | Self::Proxy
                | Self::Connected(_) => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        caller: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Connected(all) => return platform_proxy::lookup(caller, all, linker, code),
            Self::Proxy => return platform_proxy::make(caller, linker, code),
            Self::LookupAll => return lookup_all(caller, linker, code),
            Self::Interfaces => return interfaces(caller, linker, code),
            Self::Lookup => return lookup(caller, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Names => return logger::registered_names(caller, linker, code),
            Self::Query { parent } => return query(parent, linker, code),
            Self::SetLevel => return set_level(linker, code),
            Self::ObjectName => object_name::known("java.util.logging:type=Logging", linker, code)?,
        }
        Ok(Vec::new())
    }
}

fn lookup<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const REQUEST: u32 = 0;
    const MESSAGE: u32 = 1;
    let release = linker.classes.target_release();
    required(
        REQUEST,
        (release >= 17)
            .then_some("Cannot invoke \"java.lang.Class.getName()\" because \"mbeanIntf\" is null"),
        linker,
        code,
    );

    compare(PlatformLoggingContract, linker, code);
    code.push(W::If(BlockType::Empty));
    singleton(linker, code);
    code.extend([W::Return, W::End]);
    for &(class, name, descriptor) in SINGLETONS {
        compare(class, linker, code);
        let factory = reference(FACTORY, name, descriptor);
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.call(caller, &factory, false)?),
            W::Return,
            W::End,
        ]);
    }

    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    code.extend([W::LocalGet(REQUEST), W::Call(name)]);
    compare(MemoryManager, linker, code);
    compare(Collector, linker, code);
    code.push(W::I32Or);
    compare(MemoryPoolContract, linker, code);
    code.push(W::I32Or);
    compare(BufferPoolContract, linker, code);
    let multiple = if release == 8 {
        " can have zero or more than one instances"
    } else {
        " can have more than one instance"
    };
    code.extend([
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(multiple, linker)),
        W::Else,
        W::Call(word(" is not a platform management interface", linker)),
        W::End,
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(MESSAGE),
    ]);
    illegal_argument(MESSAGE, linker, code);
    Ok(vec![PAYLOAD])
}

fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn compare<R: Read + Seek>(class: Class, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker
        .classes
        .load_builtin(Builtin::Language(LanguageClass::Management(class)));
    code.extend([
        W::LocalGet(0),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
    ]);
}

fn query<R: Read + Seek>(
    parent: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FOUND: u32 = 2;
    let release = linker.classes.target_release();
    required(
        1,
        (release >= 17).then_some("Cannot invoke \"Object.hashCode()\" because \"key\" is null"),
        linker,
        code,
    );
    logger::lookup_registered(1, FOUND, linker, code);
    code.extend([
        W::LocalGet(FOUND),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    let (getter, name) = if parent {
        (
            virtual_call(
                logger::LOGGER,
                "getParent",
                "()Ljava/util/logging/Logger;",
                linker,
            )?,
            virtual_call(logger::LOGGER, "getName", STRING, linker)?,
        )
    } else {
        let caller = linker.classes.load_builtin(logger::LOGGER);
        let name = reference(Builtin::LoggingLevel, "getLevelName", STRING);
        (
            virtual_call(
                logger::LOGGER,
                "getLevel",
                "()Ljava/util/logging/Level;",
                linker,
            )?,
            linker.virtual_call(caller, &name, false)?.0,
        )
    };
    code.extend([
        W::LocalGet(FOUND),
        W::Call(getter),
        W::LocalTee(FOUND),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("", linker)),
        W::Else,
        W::LocalGet(FOUND),
        W::Call(name),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn set_level<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LOGGER_NAME: u32 = 1;
    const LEVEL_NAME: u32 = 2;
    const LOGGER: u32 = 3;
    const LEVEL: u32 = 4;
    const MESSAGE: u32 = 5;
    required(LOGGER_NAME, Some("loggerName is null"), linker, code);
    logger::lookup_registered(LOGGER_NAME, LOGGER, linker, code);
    code.extend([W::LocalGet(LOGGER), W::RefIsNull, W::If(BlockType::Empty)]);
    let suffix = if linker.classes.target_release() == 8 {
        "does not exist"
    } else {
        " does not exist"
    };
    code.extend([
        W::Call(word("Logger ", linker)),
        W::LocalGet(LOGGER_NAME),
        W::Call(word(suffix, linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(MESSAGE),
    ]);
    illegal_argument(MESSAGE, linker, code);
    code.extend([
        W::End,
        W::LocalGet(LEVEL_NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let caller = linker.classes.load_builtin(logger::LOGGER);
    let finder = reference(Builtin::LoggingLevel, "findLevel", LEVEL_QUERY);
    code.extend([
        W::LocalGet(LEVEL_NAME),
        W::Call(linker.call(caller, &finder, false)?),
        W::LocalTee(LEVEL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("Unknown level \"", linker)),
        W::LocalGet(LEVEL_NAME),
        W::Call(word("\"", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(MESSAGE),
    ]);
    illegal_argument(MESSAGE, linker, code);
    let setter = virtual_call(
        logger::LOGGER,
        "setLevel",
        "(Ljava/util/logging/Level;)V",
        linker,
    )?;
    code.extend([
        W::End,
        W::End,
        W::LocalGet(LOGGER),
        W::LocalGet(LEVEL),
        W::Call(setter),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn required<R: Read + Seek>(
    local: u32,
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(message) = message {
        code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = W::Call(word(message, linker));
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            message,
            code,
        );
        code.push(W::End);
    } else {
        nonnull(local, linker, code);
    }
}

fn illegal_argument<R: Read + Seek>(
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        code,
    );
}

// Java 8 returns unmodifiable collections. Later releases expose independent
// snapshots, but the elements still refer to the same platform objects.
pub(super) fn finish_collection<R: Read + Seek>(
    caller: u32,
    kind: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() == 8 {
        let wrapper = reference(
            Builtin::Collections(collections::Class::Collections),
            &format!("unmodifiable{kind}"),
            &format!("(Ljava/util/{kind};)Ljava/util/{kind};"),
        );
        code.push(W::Call(linker.call(caller, &wrapper, false)?));
    }
    Ok(())
}

fn interfaces<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let set = Builtin::Collections(collections::Class::HashSet);
    let ty = linker.builtin_instance(set);
    let init = linker
        .construct(caller, &reference(set, "<init>", "()V"), ty, ty)?
        .context("platform interface set")?;
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([W::StructNewDefault(ty), W::LocalTee(0), W::Call(init)]);
    for contract in SINGLETONS
        .iter()
        .map(|entry| entry.0)
        .chain(GROUPS.iter().map(|entry| entry.0))
        .chain([PlatformLoggingContract, BufferPoolContract])
    {
        let class = linker
            .classes
            .load_builtin(Builtin::Language(LanguageClass::Management(contract)));
        code.extend([
            W::LocalGet(0),
            W::Call(linker.class_mirror(class).1),
            W::Call(add),
            W::Drop,
        ]);
    }
    code.push(W::LocalGet(0));
    finish_collection(caller, "Set", linker, code)?;
    Ok(vec![PAYLOAD])
}

fn lookup_all<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    compare(BufferPoolContract, linker, code);
    code.push(W::If(BlockType::Empty));
    buffer_pool::list(caller, 2, linker, code)?;
    finish_collection(caller, "List", linker, code)?;
    code.extend([W::Return, W::End]);
    for &(contract, name) in GROUPS {
        compare(contract, linker, code);
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.call(caller, &reference(FACTORY, name, BEANS), false)?),
        ]);
        finish_collection(caller, "List", linker, code)?;
        code.extend([W::Return, W::End]);
    }
    // Delegate validation, optional beans and identity to the single-bean API.
    code.extend([
        W::LocalGet(0),
        W::Call(linker.call(
            caller,
            &reference(FACTORY, "getPlatformMXBean", PLATFORM_LOOKUP),
            false,
        )?),
        W::LocalSet(1),
    ]);
    let add = thread_info::new_list(caller, 2, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(2),
    ]);
    finish_collection(caller, "List", linker, code)?;
    Ok(vec![PAYLOAD; 2])
}

pub(in crate::wasm::bytecode) fn singleton<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let bean = linker.object_constant(FACTORY, "platformLogging").index;
    code.extend([
        W::GlobalGet(bean),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(linker.builtin_instance(LOGGING_BEAN)),
        W::GlobalSet(bean),
        W::End,
        W::GlobalGet(bean),
    ]);
}

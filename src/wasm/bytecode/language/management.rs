//! Platform management objects and their registered JMX names.

pub(in crate::wasm::bytecode) mod buffer_pool;
mod class_loading;
mod compilation;
mod composite;
pub(in crate::wasm::bytecode) mod jmx;
mod lock_info;
mod memory;
pub(in crate::wasm::bytecode) mod memory_pool;
pub(in crate::wasm::bytecode) mod object_name;
pub(in crate::wasm::bytecode) mod open_data;
pub(in crate::wasm::bytecode) mod platform_logging;
mod platform_proxy;
pub(in crate::wasm::bytecode) mod rmi;
mod runtime;
pub(in crate::wasm::bytecode) mod telemetry;
pub(in crate::wasm::bytecode) mod thread_info;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, management as metrics},
};

use super::super::{
    classes::OBJECT,
    collections,
    concat::word,
    documents::{field, virtual_call},
    exceptions::PAYLOAD,
    link::{Linker, NULL_REF},
};
use super::{Builtin, Class as LanguageClass};

const STRING: &str = "()Ljava/lang/String;";
const OBJECT_NAME: &str = "()Ljavax/management/ObjectName;";
const BEAN_TYPE: &str = "()Ljava/lang/management/OperatingSystemMXBean;";
const BEANS: &str = "()Ljava/util/List;";
const POOL_NAMES: &str = "()[Ljava/lang/String;";
const COLLECTOR_NAME: &str = "Wasmtime Copying";
const POOL_NAME: &str = "WasmGC Heap";
const FACTORY: Builtin = Builtin::Language(LanguageClass::Management(Class::Factory));
const PLATFORM: Builtin = Builtin::Language(LanguageClass::Management(Class::Platform));
const STANDARD: Builtin = Builtin::Language(LanguageClass::Management(Class::Standard));
const EXTENDED: Builtin = Builtin::Language(LanguageClass::Management(Class::Extended));
const BEAN: Builtin = Builtin::Language(LanguageClass::Management(Class::Bean));
pub(in crate::wasm::bytecode) const NAME: Builtin = Builtin::Language(LanguageClass::Management(Class::ObjectName));
const NAME_INTERFACES: &[Builtin] = &[
    jmx::builtin(jmx::Class::Query),
    Builtin::Crypto(super::super::crypto::Class::Comparable),
];
const EMITTER: Builtin = jmx::builtin(jmx::Class::NotificationEmitter);
const GC_BEAN: Builtin = Builtin::Language(LanguageClass::Management(Class::CollectorBean));
const GC_CONTRACT: Builtin = Builtin::Language(LanguageClass::Management(Class::Collector));
const MANAGER: Builtin = Builtin::Language(LanguageClass::Management(Class::MemoryManager));

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Factory,
    Platform,
    Standard,
    Extended,
    Bean,
    ObjectName,
    Jmx(jmx::Class),
    Telemetry(telemetry::Class),
    Rmi(rmi::Class),
    LockInfo,
    MonitorInfo,
    ThreadContract,
    ThreadBean,
    ThreadInfo,
    RuntimeContract,
    RuntimeBean,
    ClassLoadingContract,
    ClassLoadingBean,
    CompilationContract,
    CompilationBean,
    PlatformLoggingContract,
    PlatformLoggingBean,
    MemoryContract,
    MemoryBean,
    MemoryUsage,
    MemoryNotificationInfo,
    MemoryPoolContract,
    MemoryPoolBean,
    BufferPoolContract,
    BufferPoolBean,
    MemoryType,
    MemoryManager,
    Collector,
    CollectorBean,
}

use Class::*;

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Factory => "java/lang/management/ManagementFactory",
            Platform => "java/lang/management/PlatformManagedObject",
            Standard => "java/lang/management/OperatingSystemMXBean",
            Extended => "com/sun/management/OperatingSystemMXBean",
            Bean => "javawc/internal/OperatingSystemMXBean",
            ObjectName => "javax/management/ObjectName",
            Jmx(class) => class.name(),
            Telemetry(class) => class.name(),
            Rmi(class) => class.name(),
            LockInfo => "java/lang/management/LockInfo",
            MonitorInfo => "java/lang/management/MonitorInfo",
            ThreadContract => "java/lang/management/ThreadMXBean",
            ThreadBean => "javawc/internal/ThreadMXBean",
            ThreadInfo => "java/lang/management/ThreadInfo",
            RuntimeContract => "java/lang/management/RuntimeMXBean",
            RuntimeBean => "javawc/internal/RuntimeMXBean",
            ClassLoadingContract => "java/lang/management/ClassLoadingMXBean",
            ClassLoadingBean => "javawc/internal/ClassLoadingMXBean",
            CompilationContract => "java/lang/management/CompilationMXBean",
            CompilationBean => "javawc/internal/CompilationMXBean",
            PlatformLoggingContract => "java/lang/management/PlatformLoggingMXBean",
            PlatformLoggingBean => "javawc/internal/PlatformLoggingMXBean",
            MemoryContract => "java/lang/management/MemoryMXBean",
            MemoryBean => "javawc/internal/MemoryMXBean",
            MemoryUsage => "java/lang/management/MemoryUsage",
            MemoryNotificationInfo => "java/lang/management/MemoryNotificationInfo",
            BufferPoolContract => "java/lang/management/BufferPoolMXBean",
            BufferPoolBean => "javawc/internal/BufferPoolMXBean",
            MemoryPoolContract => "java/lang/management/MemoryPoolMXBean",
            MemoryPoolBean => "javawc/internal/MemoryPoolMXBean",
            MemoryType => "java/lang/management/MemoryType",
            MemoryManager => "java/lang/management/MemoryManagerMXBean",
            Collector => "java/lang/management/GarbageCollectorMXBean",
            CollectorBean => "javawc/internal/GarbageCollectorMXBean",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            MonitorInfo => Builtin::Language(LanguageClass::Management(LockInfo)),
            MemoryType => Builtin::Enum,
            Jmx(class) => class.parent(),
            Telemetry(class) => class.parent(),
            Rmi(class) => class.parent(),
            _ => Builtin::Object,
        }
    }

    pub fn flags(self) -> u16 {
        match self {
            Platform
            | Standard
            | Extended
            | ThreadContract
            | RuntimeContract
            | ClassLoadingContract
            | CompilationContract
            | PlatformLoggingContract
            | MemoryContract
            | BufferPoolContract
            | MemoryPoolContract
            | MemoryManager
            | Collector => PUBLIC | ABSTRACT | INTERFACE,
            Bean | ThreadBean | RuntimeBean | ClassLoadingBean | CompilationBean
            | PlatformLoggingBean | MemoryBean | MemoryPoolBean | BufferPoolBean | CollectorBean => FINAL,
            MemoryType => PUBLIC | FINAL | crate::java::classfile::ENUM,
            Factory | ObjectName | LockInfo | MonitorInfo | ThreadInfo | MemoryUsage
            | MemoryNotificationInfo => PUBLIC,
            Jmx(class) => class.flags(),
            Telemetry(class) => class.flags(),
            Rmi(class) => class.flags(),
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        const MEMORY_INTERFACES: &[Builtin] = &[
            Builtin::Language(LanguageClass::Management(MemoryContract)),
            EMITTER,
        ];
        const COLLECTOR_INTERFACES: &[Builtin] = &[GC_CONTRACT, EMITTER];
        match self {
            Standard
            | ThreadContract
            | RuntimeContract
            | ClassLoadingContract
            | CompilationContract
            | PlatformLoggingContract
            | MemoryContract
            | BufferPoolContract
            | MemoryPoolContract
            | MemoryManager => &[PLATFORM],
            Extended => &[STANDARD],
            Bean => &[EXTENDED],
            ThreadBean => &[Builtin::Language(LanguageClass::Management(ThreadContract))],
            RuntimeBean => &[Builtin::Language(LanguageClass::Management(
                RuntimeContract,
            ))],
            ClassLoadingBean => &[Builtin::Language(LanguageClass::Management(
                ClassLoadingContract,
            ))],
            CompilationBean => &[Builtin::Language(LanguageClass::Management(
                CompilationContract,
            ))],
            PlatformLoggingBean => &[Builtin::Language(LanguageClass::Management(
                PlatformLoggingContract,
            )), Builtin::Logging(crate::wasm::bytecode::logging::jul::Class::LoggingMXBean)],
            MemoryBean => MEMORY_INTERFACES,
            BufferPoolBean => &[Builtin::Language(LanguageClass::Management(BufferPoolContract))],
            MemoryPoolBean => &[Builtin::Language(LanguageClass::Management(
                MemoryPoolContract,
            ))],
            Collector => &[MANAGER],
            CollectorBean => COLLECTOR_INTERFACES,
            ObjectName => NAME_INTERFACES,
            Jmx(class) => class.interfaces(),
            Telemetry(class) => class.interfaces(),
            Rmi(class) => class.interfaces(),
            _ => &[],
        }
    }

    pub(in crate::wasm::bytecode) fn instance_fields(
        self,
    ) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            Jmx(k) => k.instance_fields(),
            Rmi(k) => k.instance_fields(),
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            ObjectName => object_name::FIELDS,
            Jmx(class) => class.fields(),
            Telemetry(class) => class.fields(),
            Rmi(class) => class.fields(),
            LockInfo => lock_info::LOCK_FIELDS,
            MonitorInfo => lock_info::MONITOR_FIELDS,
            ThreadInfo => thread_info::FIELDS,
            MemoryUsage => memory::FIELDS,
            MemoryBean | CollectorBean => &[PAYLOAD],
            MemoryNotificationInfo => &[PAYLOAD, PAYLOAD, ValType::I64],
            MemoryPoolBean | BufferPoolBean => memory_pool::FIELDS,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    OperatingSystem,
    ObjectName,
    ThreadObjectName,
    GarbageCollectors,
    CollectorObjectName,
    CollectorName,
    CollectorPools,
    CollectorValid,
    CollectorMetric(i32),
    BufferMetric(&'static str),
    Property(&'static str),
    Processors,
    Quantity(i32),
    Load(i32),
    Historical {
        name: &'static str,
        descriptor: &'static str,
    },
    Modern(Option<(Import, i32)>),
    Jmx(jmx::Method),
    Telemetry(telemetry::Method),
    Rmi(rmi::Method),
    Name(object_name::Method),
    FromData(Class),
    Lock(lock_info::Method),
    Threads(thread_info::Method),
    Runtime(runtime::Method),
    ClassLoading(class_loading::Method),
    Compilation(compilation::Method),
    PlatformLogging(platform_logging::Method),
    Memory(memory::Method),
    MemoryPool(memory_pool::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ThreadInfo, "from", "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/ThreadInfo;") => Self::FromData(ThreadInfo),
        (MemoryUsage, "from", "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/MemoryUsage;") => Self::FromData(MemoryUsage),
        (MemoryNotificationInfo, "from", "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/MemoryNotificationInfo;") => Self::FromData(MemoryNotificationInfo),
        (MonitorInfo, "from", "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/MonitorInfo;") => Self::FromData(MonitorInfo),
        (LockInfo, "from", "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/LockInfo;") => Self::FromData(LockInfo),
        (Factory, "getOperatingSystemMXBean", BEAN_TYPE) => Self::OperatingSystem,
        (Factory, "getGarbageCollectorMXBeans" | "getMemoryManagerMXBeans", BEANS) => Self::GarbageCollectors,
        (BufferPoolContract, "getName", STRING) => Self::Abstract,
        (BufferPoolContract, "getCount" | "getTotalCapacity" | "getMemoryUsed", "()J") => Self::Abstract,
        (BufferPoolBean, "getName", STRING) => Self::BufferMetric("getName"),
        (BufferPoolBean, "getObjectName", OBJECT_NAME) => Self::BufferMetric("getObjectName"),
        (BufferPoolBean, "getCount", "()J") => Self::BufferMetric("getCount"),
        (BufferPoolBean, "getTotalCapacity", "()J") => Self::BufferMetric("getTotalCapacity"),
        (BufferPoolBean, "getMemoryUsed", "()J") => Self::BufferMetric("getMemoryUsed"),
        (Collector, "getCollectionCount" | "getCollectionTime", "()J") => Self::Abstract,
        (MemoryManager, "getName", STRING) => Self::Abstract,
        (MemoryManager, "getMemoryPoolNames", POOL_NAMES) => Self::Abstract,
        (MemoryManager, "isValid", "()Z") => Self::Abstract,
        (CollectorBean, "getCollectionCount", "()J") => Self::CollectorMetric(metrics::GC_COLLECTION_COUNT),
        (CollectorBean, "getCollectionTime", "()J") => Self::CollectorMetric(metrics::GC_COLLECTION_TIME),
        (CollectorBean, "getName", STRING) => Self::CollectorName,
        (CollectorBean, "getMemoryPoolNames", POOL_NAMES) => Self::CollectorPools,
        (CollectorBean, "getObjectName", OBJECT_NAME) => Self::CollectorObjectName,
        (CollectorBean, "isValid", "()Z") => Self::CollectorValid,
        (Platform, "getObjectName", OBJECT_NAME) => Self::Abstract,
        (Standard, "getName" | "getArch" | "getVersion", STRING) => Self::Abstract,
        (Standard, "getAvailableProcessors", "()I") => Self::Abstract,
        (Standard, "getSystemLoadAverage", "()D") => Self::Abstract,
        (Extended, "getCommittedVirtualMemorySize" | "getTotalSwapSpaceSize" | "getFreeSwapSpaceSize" | "getProcessCpuTime" | "getFreeMemorySize" | "getTotalMemorySize", "()J") => Self::Abstract,
        (Extended, "getCpuLoad" | "getProcessCpuLoad", "()D") => Self::Abstract,
        (Extended, "getFreePhysicalMemorySize", "()J") => Self::Historical { name: "getFreeMemorySize", descriptor: "()J" },
        (Extended, "getTotalPhysicalMemorySize", "()J") => Self::Historical { name: "getTotalMemorySize", descriptor: "()J" },
        (Extended, "getSystemCpuLoad", "()D") => Self::Historical { name: "getCpuLoad", descriptor: "()D" },
        (Bean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
        (ThreadBean, "getObjectName", OBJECT_NAME) => Self::ThreadObjectName,
        (Bean, "getName", STRING) => Self::Property("os.name"),
        (Bean, "getArch", STRING) => Self::Property("os.arch"),
        (Bean, "getVersion", STRING) => Self::Property("os.version"),
        (Bean, "getAvailableProcessors", "()I") => Self::Processors,
        (Bean, "getSystemLoadAverage", "()D") => Self::Load(metrics::LOAD_AVERAGE),
        (Bean, "getCommittedVirtualMemorySize", "()J") => Self::Quantity(metrics::COMMITTED_VIRTUAL_MEMORY),
        (Bean, "getTotalSwapSpaceSize", "()J") => Self::Quantity(metrics::TOTAL_SWAP),
        (Bean, "getFreeSwapSpaceSize", "()J") => Self::Quantity(metrics::FREE_SWAP),
        (Bean, "getProcessCpuTime", "()J") => Self::Quantity(metrics::PROCESS_CPU_TIME),
        (Bean, "getFreePhysicalMemorySize" | "getFreeMemorySize", "()J") => Self::Quantity(metrics::FREE_MEMORY),
        (Bean, "getTotalPhysicalMemorySize" | "getTotalMemorySize", "()J") => Self::Quantity(metrics::TOTAL_MEMORY),
        (Bean, "getSystemCpuLoad" | "getCpuLoad", "()D") => Self::Load(metrics::SYSTEM_CPU_LOAD),
        (Bean, "getProcessCpuLoad", "()D") => Self::Load(metrics::PROCESS_CPU_LOAD),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if let Class::Rmi(k) = class {
            return rmi::Method::operation(k, name, descriptor).map(Self::Rmi);
        }
        if let Class::Telemetry(k) = class {
            return telemetry::Method::lookup(k, name, descriptor).map(Self::Telemetry);
        }
        Self::operation(class, name, descriptor)
            .or_else(|| jmx::Method::find(class, name, descriptor).map(Self::Jmx))
            .or_else(|| object_name::Method::operation(class, name, descriptor).map(Self::Name))
            .or_else(|| lock_info::Method::operation(class, name, descriptor).map(Self::Lock))
            .or_else(|| thread_info::Method::find(class, name, descriptor).map(Self::Threads))
            .or_else(|| runtime::Method::operation(class, name, descriptor).map(Self::Runtime))
            .or_else(|| {
                class_loading::Method::operation(class, name, descriptor).map(Self::ClassLoading)
            })
            .or_else(|| {
                compilation::Method::operation(class, name, descriptor).map(Self::Compilation)
            })
            .or_else(|| {
                platform_logging::Method::operation(class, name, descriptor)
                    .map(Self::PlatformLogging)
            })
            .or_else(|| memory::Method::operation(class, name, descriptor).map(Self::Memory))
            .or_else(|| {
                memory_pool::Method::operation(class, name, descriptor).map(Self::MemoryPool)
            })
            .map(|method| {
                if matches!(
                    name,
                    "getFreeMemorySize" | "getTotalMemorySize" | "getCpuLoad"
                ) {
                    match method {
                        Self::Abstract => Self::Modern(None),
                        Self::Quantity(kind) => {
                            Self::Modern(Some((Import::OperatingSystemMemory, kind)))
                        }
                        Self::Load(kind) => Self::Modern(Some((Import::OperatingSystemLoad, kind))),
                        _ => unreachable!("modern operating system metric"),
                    }
                } else {
                    method
                }
            })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(jmx::Method::signatures(class))
            .chain(
                match class {
                    Class::Telemetry(k) => Some(k),
                    _ => None,
                }
                .into_iter()
                .flat_map(telemetry::Method::signatures),
            )
            .chain(
                match class {
                    Class::Rmi(k) => Some(k),
                    _ => None,
                }
                .into_iter()
                .flat_map(rmi::Method::operation_signatures),
            )
            .chain(object_name::Method::operation_signatures(class))
            .chain(lock_info::Method::operation_signatures(class))
            .chain(thread_info::Method::signatures(class))
            .chain(runtime::Method::operation_signatures(class))
            .chain(class_loading::Method::operation_signatures(class))
            .chain(compilation::Method::operation_signatures(class))
            .chain(platform_logging::Method::operation_signatures(class))
            .chain(memory::Method::operation_signatures(class))
            .chain(memory_pool::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Modern(_) => 14,
            Self::Rmi(method) => method.since(),
            Self::Threads(method) => method.since(),
            Self::Runtime(method) => method.since(),
            _ => 8,
        }
    }

    pub(super) fn flags(self, release: u16) -> u16 {
        match self {
            Self::Threads(method) => return method.flags(),
            Self::Runtime(method) => return method.flags(),
            Self::ClassLoading(method) => return method.flags(),
            Self::Compilation(method) => return method.flags(),
            Self::PlatformLogging(method) => return method.flags(),
            Self::Memory(method) => return method.flags(),
            Self::MemoryPool(method) => return method.flags(),
            Self::Jmx(method) => return method.flags(release),
            Self::Telemetry(method) => return method.flags(),
            Self::Rmi(method) => return method.flags(),
            Self::Name(method) => return method.flags(),
            _ => {}
        }
        PUBLIC
            | match self {
                Self::FromData(_) | Self::OperatingSystem | Self::GarbageCollectors => STATIC,
                Self::Abstract | Self::Modern(None) => ABSTRACT,
                Self::Historical { .. } if release < 14 => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::FromData(kind) => return composite::read(class, kind, linker, code),
            Self::Lock(method) => return method.emit(class, linker, code),
            Self::Jmx(method) => return method.emit(class, linker, code),
            Self::Telemetry(method) => return method.emit(class, linker, code),
            Self::Rmi(method) => return method.emit(class, linker, code),
            Self::Name(method) => return method.emit(class, linker, code),
            Self::Threads(method) => return method.emit(class, linker, code),
            Self::Runtime(method) => return method.emit(class, linker, code),
            Self::ClassLoading(method) => return method.emit(linker, code),
            Self::Compilation(method) => return method.emit(linker, code),
            Self::PlatformLogging(method) => return method.emit(class, linker, code),
            Self::Memory(method) => return method.emit(class, linker, code),
            Self::MemoryPool(method) => return method.emit(class, linker, code),
            Self::Abstract | Self::Modern(None) => code.push(W::Unreachable),
            Self::OperatingSystem => operating_system(linker, code),
            Self::ObjectName => object_name::known("java.lang:type=OperatingSystem", linker, code)?,
            Self::ThreadObjectName => object_name::known("java.lang:type=Threading", linker, code)?,
            Self::GarbageCollectors => return garbage_collectors(class, linker, code),
            Self::CollectorObjectName => {
                object_name::known(
                    &format!("java.lang:type=GarbageCollector,name={COLLECTOR_NAME}"),
                    linker,
                    code,
                )?;
            }
            Self::BufferMetric(name) => buffer_pool::read(class, name, linker, code)?,
            Self::CollectorName => code.push(W::Call(word(COLLECTOR_NAME, linker))),
            Self::CollectorPools => {
                code.extend([
                    W::Call(word(POOL_NAME, linker)),
                    W::ArrayNewFixed {
                        array_type_index: linker.classes.load("[Ljava/lang/String;")?,
                        array_size: 1,
                    },
                ]);
            }
            Self::CollectorValid => code.push(W::I32Const(1)),
            Self::CollectorMetric(metric) => {
                measure(Import::GarbageCollectorMetric, metric, linker, code)
            }
            Self::Property(name) => {
                let query = reference(
                    Builtin::System,
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                );
                code.extend([
                    W::Call(word(name, linker)),
                    W::Call(linker.call(OBJECT, &query, false)?),
                ]);
            }
            Self::Processors => code.push(W::Call(linker.import(Import::AvailableProcessors))),
            Self::Quantity(kind) => measure(Import::OperatingSystemMemory, kind, linker, code),
            Self::Load(kind) => measure(Import::OperatingSystemLoad, kind, linker, code),
            Self::Modern(Some((import, kind))) => measure(import, kind, linker, code),
            Self::Historical { name, descriptor } => {
                if linker.classes.target_release() < 14 {
                    code.push(W::Unreachable);
                } else {
                    let call = virtual_call(EXTENDED, name, descriptor, linker)?;
                    code.extend([W::LocalGet(0), W::Call(call)]);
                }
            }
        }
        Ok(Vec::new())
    }
}

fn operating_system<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let cache = linker.object_constant(FACTORY, "operatingSystem").index;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(linker.builtin_instance(BEAN)),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
}

fn garbage_collectors<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bean = linker.builtin_instance(GC_BEAN);
    let cached = linker.object_constant(GC_BEAN, "INSTANCE").index;
    let list = Builtin::Collections(collections::Class::ArrayList);
    let list_class = linker.builtin_instance(list);
    let initialize = linker
        .construct(
            class,
            &reference(list, "<init>", "()V"),
            list_class,
            list_class,
        )?
        .context("ArrayList constructor for management beans")?;
    let append = virtual_call(list, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::GlobalGet(cached),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(bean),
        W::GlobalSet(cached),
        W::End,
        W::StructNewDefault(list_class),
        W::LocalTee(0),
        W::Call(initialize),
        W::LocalGet(0),
        W::GlobalGet(cached),
        W::Call(append),
        W::Drop,
        W::LocalGet(0),
    ]);
    Ok(vec![PAYLOAD])
}

fn measure<R: Read + Seek>(
    import: Import,
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::I32Const(kind), W::Call(linker.import(import))]);
}

fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

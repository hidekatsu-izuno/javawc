//! Memory pool beans for the WasmGC heap and Wasmtime module images.

use super::*;
use crate::wasm::bytecode::{enums, exceptions};

const BEAN: Builtin = Builtin::Language(LanguageClass::Management(MemoryPoolBean));
const TYPE: Builtin = Builtin::Language(LanguageClass::Management(MemoryType));
const SNAPSHOT: Builtin = Builtin::Language(LanguageClass::Management(MemoryUsage));
const IMAGE_NAME: &str = "Wasmtime Module Images";
const USAGE: &str = "()Ljava/lang/management/MemoryUsage;";
const TYPE_GETTER: &str = "()Ljava/lang/management/MemoryType;";
const TYPE_ARRAY: &str = "()[Ljava/lang/management/MemoryType;";
const TYPE_BY_NAME: &str = "(Ljava/lang/String;)Ljava/lang/management/MemoryType;";
pub(super) const FIELDS: &[ValType] = &[ValType::I32];
pub(in crate::wasm::bytecode) const TYPES: &[&str] = &["HEAP", "NON_HEAP"];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Abstract,
    Name,
    Type,
    ManagerNames,
    ObjectName,
    Current,
    Peak,
    AfterCollection,
    ResetPeak,
    Valid,
    UnsupportedThreshold,
    ThresholdError(bool),
    TypeValues,
    TypeByName,
    TypeText,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Factory, "getMemoryPoolMXBeans", BEANS) => Self::Factory,
        (MemoryPoolContract, "getName", STRING) => Self::Abstract,
        (MemoryPoolContract, "getType", TYPE_GETTER) => Self::Abstract,
        (MemoryPoolContract, "getMemoryManagerNames", POOL_NAMES) => Self::Abstract,
        (MemoryPoolContract, "getUsage" | "getPeakUsage" | "getCollectionUsage", USAGE) => Self::Abstract,
        (MemoryPoolContract, "resetPeakUsage", "()V") => Self::Abstract,
        (MemoryPoolContract, "isValid" | "isUsageThresholdSupported" | "isCollectionUsageThresholdSupported" | "isUsageThresholdExceeded" | "isCollectionUsageThresholdExceeded", "()Z") => Self::Abstract,
        (MemoryPoolContract, "getUsageThreshold" | "getCollectionUsageThreshold" | "getUsageThresholdCount" | "getCollectionUsageThresholdCount", "()J") => Self::Abstract,
        (MemoryPoolContract, "setUsageThreshold" | "setCollectionUsageThreshold", "(J)V") => Self::Abstract,
        (MemoryPoolBean, "getName", STRING) => Self::Name,
        (MemoryPoolBean, "getType", TYPE_GETTER) => Self::Type,
        (MemoryPoolBean, "getMemoryManagerNames", POOL_NAMES) => Self::ManagerNames,
        (MemoryPoolBean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
        (MemoryPoolBean, "getUsage", USAGE) => Self::Current,
        (MemoryPoolBean, "getPeakUsage", USAGE) => Self::Peak,
        (MemoryPoolBean, "getCollectionUsage", USAGE) => Self::AfterCollection,
        (MemoryPoolBean, "resetPeakUsage", "()V") => Self::ResetPeak,
        (MemoryPoolBean, "isValid", "()Z") => Self::Valid,
        (MemoryPoolBean, "isUsageThresholdSupported" | "isCollectionUsageThresholdSupported", "()Z") => Self::UnsupportedThreshold,
        (MemoryPoolBean, "isUsageThresholdExceeded", "()Z") => Self::ThresholdError(false),
        (MemoryPoolBean, "isCollectionUsageThresholdExceeded", "()Z") => Self::ThresholdError(true),
        (MemoryPoolBean, "getUsageThreshold" | "getUsageThresholdCount", "()J") => Self::ThresholdError(false),
        (MemoryPoolBean, "getCollectionUsageThreshold" | "getCollectionUsageThresholdCount", "()J") => Self::ThresholdError(true),
        (MemoryPoolBean, "setUsageThreshold", "(J)V") => Self::ThresholdError(false),
        (MemoryPoolBean, "setCollectionUsageThreshold", "(J)V") => Self::ThresholdError(true),
        (MemoryType, "values", TYPE_ARRAY) => Self::TypeValues,
        (MemoryType, "valueOf", TYPE_BY_NAME) => Self::TypeByName,
        (MemoryType, "toString", STRING) => Self::TypeText,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory | Self::TypeValues | Self::TypeByName => STATIC,
                Self::Abstract => ABSTRACT,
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
            Self::Factory => return factory(class, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Name => select(
                class,
                PAYLOAD,
                W::Call(word(POOL_NAME, linker)),
                W::Call(word(IMAGE_NAME, linker)),
                code,
            ),
            Self::Type => {
                let enum_class = linker.classes.load_builtin(TYPE);
                code.push(W::Call(linker.initialize(enum_class)));
                let heap = linker.object_constant(TYPE, TYPES[0]).index;
                let non_heap = linker.object_constant(TYPE, TYPES[1]).index;
                select(
                    class,
                    PAYLOAD,
                    W::GlobalGet(heap),
                    W::GlobalGet(non_heap),
                    code,
                );
            }
            Self::ManagerNames => manager_names(class, linker, code)?,
            Self::ObjectName => {
                field(class, 0, 0, code);
                code.push(W::If(BlockType::Result(PAYLOAD)));
                object_name::known(
                    &format!("java.lang:type=MemoryPool,name={IMAGE_NAME}"),
                    linker,
                    code,
                )?;
                code.push(W::Else);
                object_name::known(
                    &format!("java.lang:type=MemoryPool,name={POOL_NAME}"),
                    linker,
                    code,
                )?;
                code.push(W::End);
            }
            Self::Current | Self::Peak => {
                select(
                    class,
                    ValType::I32,
                    W::I32Const(if matches!(self, Self::Peak) {
                        metrics::MEMORY_HEAP_PEAK
                    } else {
                        metrics::MEMORY_HEAP
                    }),
                    W::I32Const(metrics::MEMORY_NON_HEAP),
                    code,
                );
                code.extend([
                    W::Call(linker.import(Import::MemoryUsageSample)),
                    W::StructNew(linker.builtin_instance(SNAPSHOT)),
                ]);
            }
            Self::AfterCollection => return collection_usage(class, linker, code),
            Self::ResetPeak => {
                field(class, 0, 0, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(metrics::MEMORY_RESET_HEAP_PEAK),
                    W::I32Const(0),
                    W::Call(linker.import(Import::MemoryManagementControl)),
                    W::Drop,
                    W::End,
                ]);
            }
            Self::Valid => code.push(W::I32Const(1)),
            Self::UnsupportedThreshold => code.push(W::I32Const(0)),
            Self::ThresholdError(collection) => {
                let message = if collection {
                    "CollectionUsage threshold is not supported"
                } else {
                    "Usage threshold is not supported"
                };
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::UnsupportedOperationException),
                    W::Call(word(message, linker)),
                    code,
                );
            }
            Self::TypeValues => enums::values(TYPE, linker, code)?,
            Self::TypeByName => return type_by_name(linker, code),
            Self::TypeText => {
                field(linker.classes.load_builtin(Builtin::Enum), 1, 0, code);
                code.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("Non-heap memory", linker)),
                    W::Else,
                    W::Call(word("Heap memory", linker)),
                    W::End,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn select(
    class: u32,
    result: ValType,
    heap: W<'static>,
    non_heap: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    field(class, 0, 0, code);
    code.extend([
        W::If(BlockType::Result(result)),
        non_heap,
        W::Else,
        heap,
        W::End,
    ]);
}

fn factory<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bean = linker.builtin_instance(BEAN);
    let list = Builtin::Collections(collections::Class::ArrayList);
    let list_class = linker.builtin_instance(list);
    let initialize = linker
        .construct(
            class,
            &reference(list, "<init>", "()V"),
            list_class,
            list_class,
        )?
        .context("ArrayList constructor for memory pool beans")?;
    let append = virtual_call(list, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::StructNewDefault(list_class),
        W::LocalTee(0),
        W::Call(initialize),
    ]);
    for (kind, name) in [(0, POOL_NAME), (1, IMAGE_NAME)] {
        let slot = linker.object_constant(BEAN, name).index;
        code.extend([
            W::GlobalGet(slot),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(kind),
            W::StructNew(bean),
            W::GlobalSet(slot),
            W::End,
            W::LocalGet(0),
            W::GlobalGet(slot),
            W::Call(append),
            W::Drop,
        ]);
    }
    code.push(W::LocalGet(0));
    Ok(vec![PAYLOAD])
}

fn manager_names<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    field(class, 0, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        },
        W::Else,
        W::Call(word(COLLECTOR_NAME, linker)),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 1,
        },
        W::End,
    ]);
    Ok(())
}

fn collection_usage<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const USED: u32 = 1;
    const COMMITTED: u32 = 2;
    const MAX: u32 = 3;
    field(class, 0, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::I32Const(metrics::MEMORY_HEAP_COLLECTION),
        W::Call(linker.import(Import::MemoryUsageSample)),
        W::LocalSet(MAX),
        W::LocalSet(COMMITTED),
        W::LocalTee(USED),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(USED),
        W::LocalGet(COMMITTED),
        W::LocalGet(MAX),
        W::StructNew(linker.builtin_instance(SNAPSHOT)),
    ]);
    Ok(vec![ValType::I64; 3])
}

fn type_by_name<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(TYPE);
    code.extend([
        W::Call(linker.initialize(class)),
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word("Name is null", linker)),
        code,
    );
    code.push(W::End);
    let equals = linker.string_equals();
    for name in TYPES {
        code.extend([
            W::LocalGet(0),
            W::Call(word(name, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::GlobalGet(linker.object_constant(TYPE, name).index),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::Call(word(
            "No enum constant java.lang.management.MemoryType.",
            linker,
        )),
        W::LocalGet(0),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(1),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(1),
        code,
    );
    Ok(vec![PAYLOAD])
}

//! Platform memory management and immutable MemoryUsage snapshots.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, documents::cast, exceptions};

const CONTRACT: &str = "()Ljava/lang/management/MemoryMXBean;";
const USAGE: &str = "()Ljava/lang/management/MemoryUsage;";
const BEAN: Builtin = Builtin::Language(LanguageClass::Management(Class::MemoryBean));
const SNAPSHOT: Builtin =
    Builtin::Language(LanguageClass::Management(Class::MemoryUsage));
const ENTRY: &str = "(Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";
const LISTENER: &str = "(Ljavax/management/NotificationListener;)V";
const INIT: u32 = 0;
const USED: u32 = 1;
const COMMITTED: u32 = 2;
const MAX: u32 = 3;
pub(super) const FIELDS: &[ValType] = &[ValType::I64; 4];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    NoticeInfo(bool),
    Listen(bool, bool),
    Abstract,
    Sample(i32),
    Control(i32, bool),
    Collect,
    ObjectName,
    Init,
    Notification,
    Get(u32),
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (MemoryBean | CollectorBean, "getNotificationInfo", "()[Ljavax/management/MBeanNotificationInfo;") => Self::NoticeInfo(class == CollectorBean),
        (MemoryBean | CollectorBean, "addNotificationListener", ENTRY) => Self::Listen(true, true),
        (MemoryBean | CollectorBean, "removeNotificationListener", ENTRY | LISTENER) => Self::Listen(false, descriptor == ENTRY),
        (Factory, "getMemoryMXBean", CONTRACT) => Self::Factory,
        (MemoryContract, "getHeapMemoryUsage" | "getNonHeapMemoryUsage", USAGE) => Self::Abstract,
        (MemoryContract, "getObjectPendingFinalizationCount", "()I") => Self::Abstract,
        (MemoryContract, "isVerbose", "()Z") => Self::Abstract,
        (MemoryContract, "setVerbose", "(Z)V") => Self::Abstract,
        (MemoryContract, "gc", "()V") => Self::Abstract,
        (MemoryBean, "getHeapMemoryUsage", USAGE) => Self::Sample(metrics::MEMORY_HEAP),
        (MemoryBean, "getNonHeapMemoryUsage", USAGE) => Self::Sample(metrics::MEMORY_NON_HEAP),
        (MemoryBean, "getObjectPendingFinalizationCount", "()I") => Self::Control(metrics::MEMORY_PENDING_FINALIZATION, false),
        (MemoryBean, "isVerbose", "()Z") => Self::Control(metrics::MEMORY_VERBOSE, false),
        (MemoryBean, "setVerbose", "(Z)V") => Self::Control(metrics::MEMORY_SET_VERBOSE, true),
        (MemoryBean, "gc", "()V") => Self::Collect,
        (MemoryBean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
        (MemoryNotificationInfo, "<init>", "(Ljava/lang/String;Ljava/lang/management/MemoryUsage;J)V") => Self::Notification,
        (MemoryNotificationInfo, "getPoolName", STRING) => Self::Get(0),
        (MemoryNotificationInfo, "getUsage", USAGE) => Self::Get(1),
        (MemoryNotificationInfo, "getCount", "()J") => Self::Get(2),
        (MemoryUsage, "<init>", "(JJJJ)V") => Self::Init,
        (MemoryUsage, "getInit", "()J") => Self::Get(INIT),
        (MemoryUsage, "getUsed", "()J") => Self::Get(USED),
        (MemoryUsage, "getCommitted", "()J") => Self::Get(COMMITTED),
        (MemoryUsage, "getMax", "()J") => Self::Get(MAX),
        (MemoryUsage, "toString", STRING) => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory => STATIC,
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
            Self::NoticeInfo(gc) => notifications(gc, linker, code)?,
            Self::Listen(add, exact) => return listen(class, add, exact, linker, code),
            Self::Factory => {
                let bean = linker.object_constant(FACTORY, "memory").index;
                code.extend([
                    W::GlobalGet(bean),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(linker.builtin_instance(BEAN)),
                    W::GlobalSet(bean),
                    W::End,
                    W::GlobalGet(bean),
                ]);
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::Sample(kind) => code.extend([
                W::I32Const(kind),
                W::Call(linker.import(Import::MemoryUsageSample)),
                W::StructNew(linker.builtin_instance(SNAPSHOT)),
            ]),
            Self::Control(operation, set) => {
                code.extend([
                    W::I32Const(operation),
                    if set { W::LocalGet(1) } else { W::I32Const(0) },
                    W::Call(linker.import(Import::MemoryManagementControl)),
                ]);
                if set {
                    code.push(W::Drop);
                }
            }
            Self::Collect => code.push(W::Call(linker.import(Import::CollectGarbage))),
            Self::ObjectName => object_name::known("java.lang:type=Memory", linker, code)?,
            Self::Notification => initialize_notification(class, linker, code),
            Self::Init => return initialize(class, linker, code),
            Self::Get(member) => field(class, member, 0, code),
            Self::Text => text(class, linker, code)?,
        }
        Ok(Vec::new())
    }
}

fn decimal<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Builtin::Wrapper(Primitive::Long).name().into(),
            name: "toString".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )
}

fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let decimal = decimal(class, linker)?;
    for (field, limit, prefix, suffix) in [
        (INIT, -1, "init parameter = ", " is negative but not -1."),
        (MAX, -1, "max parameter = ", " is negative but not -1."),
        (USED, 0, "used parameter = ", " is negative."),
        (COMMITTED, 0, "committed parameter = ", " is negative."),
    ] {
        code.extend([
            W::LocalGet(field + 1),
            W::I64Const(limit),
            W::I64LtS,
            W::If(BlockType::Empty),
            W::Call(word(prefix, linker)),
            W::LocalGet(field + 1),
            W::Call(decimal),
            W::Call(word(suffix, linker)),
        ]);
        invalid(3, linker, code);
    }
    code.extend([
        W::LocalGet(USED + 1),
        W::LocalGet(COMMITTED + 1),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    ordered(
        USED,
        COMMITTED,
        "used = ",
        " should be <= committed = ",
        decimal,
        linker,
        code,
    );
    code.extend([
        W::LocalGet(MAX + 1),
        W::I64Const(0),
        W::I64GeS,
        W::LocalGet(COMMITTED + 1),
        W::LocalGet(MAX + 1),
        W::I64GtS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    ordered(
        COMMITTED,
        MAX,
        "committed = ",
        " should be < max = ",
        decimal,
        linker,
        code,
    );
    for member in [INIT, USED, COMMITTED, MAX] {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(member + 1),
            W::StructSet {
                struct_type_index: class,
                field_index: member,
            },
        ]);
    }
    Ok(vec![PAYLOAD])
}

fn ordered<R: Read + Seek>(
    left: u32,
    right: u32,
    prefix: &str,
    middle: &str,
    decimal: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Call(word(prefix, linker)),
        W::LocalGet(left + 1),
        W::Call(decimal),
        W::Call(word(middle, linker)),
        W::LocalGet(right + 1),
        W::Call(decimal),
    ]);
    invalid(4, linker, code);
}

fn invalid<R: Read + Seek>(parts: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    const MESSAGE: u32 = 5;
    code.extend([
        W::Call(linker.concatenate_strings(parts)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.push(W::End);
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let decimal = decimal(class, linker)?;
    for (member, label) in [
        (INIT, "init = "),
        (USED, " used = "),
        (COMMITTED, " committed = "),
        (MAX, " max = "),
    ] {
        code.push(W::Call(word(label, linker)));
        field(class, member, 0, code);
        code.extend([W::Call(decimal), W::Call(word("(", linker))]);
        field(class, member, 0, code);
        code.extend([
            W::I64Const(10),
            W::I64ShrS,
            W::Call(decimal),
            W::Call(word("K)", linker)),
        ]);
    }
    code.push(W::Call(linker.concatenate_strings(20)));
    Ok(())
}

fn initialize_notification<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for (slot, message) in [(1, "Null poolName"), (2, "Null usage")] {
        code.extend([W::LocalGet(slot), W::RefIsNull]);
        composite::reject_if(Builtin::NullPointerException, message, linker, code);
    }
    for index in 0..3 {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(index + 1),
            W::StructSet {
                struct_type_index: class,
                field_index: index,
            },
        ]);
    }
}

pub(super) fn notifications<R: Read + Seek>(
    gc: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (description, types) = if gc {
        (
            "GC Notification",
            &["com.sun.management.gc.notification"][..],
        )
    } else {
        (
            "Memory Notification",
            &[
                "java.management.memory.threshold.exceeded",
                "java.management.memory.collection.threshold.exceeded",
            ][..],
        )
    };
    c.extend([
        W::Call(word("javax.management.Notification", l)),
        W::Call(word(description, l)),
        W::RefNull(NULL_REF),
    ]);
    for ty in types {
        c.push(W::Call(word(ty, l)));
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: types.len() as u32,
        },
        W::StructNew(l.builtin_instance(jmx::builtin(jmx::Class::NotificationInfo))),
        W::ArrayNewFixed {
            array_type_index: l
                .classes
                .load("[Ljavax/management/MBeanNotificationInfo;")?,
            array_size: 1,
        },
    ]);
    Ok(())
}

// Keep listener state on the singleton so direct and MBeanServer registrations
// address the same broadcaster. No list is allocated for read-only clients.
fn listen<R: Read + Seek>(
    class: u32,
    add: bool,
    exact: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let support = jmx::builtin(jmx::Class::NotificationSupport);
    let ty = l.builtin_instance(support);
    let slot = if exact { 4 } else { 2 };
    let init = l
        .construct(class, &reference(support, "<init>", "()V"), ty, ty)?
        .context("notification support constructor")?;
    field(class, 0, 0, c);
    c.extend([
        W::LocalTee(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(slot),
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(slot),
        W::StructSet {
            struct_type_index: class,
            field_index: 0,
        },
        W::End,
        W::LocalGet(slot),
    ]);
    c.extend((1..slot).map(W::LocalGet));
    c.push(W::Call(virtual_call(
        support,
        if add {
            "addNotificationListener"
        } else {
            "removeNotificationListener"
        },
        if exact { ENTRY } else { LISTENER },
        l,
    )?));
    Ok(vec![PAYLOAD])
}

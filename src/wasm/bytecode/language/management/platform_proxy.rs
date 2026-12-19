//! ManagementFactory.newPlatformMXBeanProxy uses the same invocation handler
//! as JMX.newMXBeanProxy after checking the interface loader and remote type.
use super::*;
use crate::wasm::bytecode::{documents::nonnull, exceptions, instant::static_call};

pub(super) fn make<R: Read + Seek>(
    caller: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 3;
    const TEMP: u32 = 4;
    let server = jmx::builtin(jmx::Class::ServerConnection);
    let test = virtual_call(
        server,
        "isInstanceOf",
        "(Ljavax/management/ObjectName;Ljava/lang/String;)Z",
        l,
    )?;
    let error = l.exception(Builtin::IllegalArgumentException);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalTee(TEMP),
        W::RefIsNull,
    ]);
    if l.classes.target_release() >= 9 {
        c.extend([
            W::LocalGet(TEMP),
            W::Call(static_call(
                caller,
                Builtin::ClassLoader,
                "getPlatformClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
            W::RefEq,
            W::I32Or,
        ]);
    }
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_detail(
        error,
        [
            W::LocalGet(1),
            W::Call(word(" is not a platform MXBean", l)),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.push(W::End);

    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::Call(static_call(
            caller,
            NAME,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            l,
        )?),
        W::LocalSet(TARGET),
    ]);
    nonnull(0, l, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(TARGET),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
        W::Call(test),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        error,
        [
            W::LocalGet(1),
            W::Call(word(" is not an instance of ", l)),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::Class, "toString", STRING, l)?),
            W::Call(l.concatenate_strings(3)),
        ],
        c,
    );
    c.extend([W::End,W::LocalGet(0),W::LocalGet(TARGET),W::LocalGet(2),W::LocalGet(0),W::LocalGet(TARGET),
        W::Call(word("javax.management.NotificationEmitter",l)),W::Call(test),
        W::Call(static_call(caller,jmx::builtin(jmx::Class::JmxApi),"newMXBeanProxy","(Ljavax/management/MBeanServerConnection;Ljavax/management/ObjectName;Ljava/lang/Class;Z)Ljava/lang/Object;",l)?),W::Return]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(TEMP));
    for kind in [jmx::Class::MalformedName, jmx::Class::InstanceNotFound] {
        let ty = l.classes.load_builtin(jmx::builtin(kind));
        c.push(W::LocalGet(TEMP));
        l.type_test(ty, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(TEMP),
            W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
            W::LocalSet(TARGET),
        ]);
        c.extend(exceptions::new_throwable(
            error,
            W::LocalGet(TEMP),
            W::LocalGet(TARGET),
            true,
        ));
        c.extend([W::Throw(exceptions::TAG), W::End]);
    }
    c.extend([W::LocalGet(TEMP), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD; 2])
}

const CONNECTION: u32 = 0;
const CONTRACT: u32 = 1;
const PATTERN: u32 = 2;
const EXTRA: u32 = 3;
const RESULT: u32 = 4;
const NAMES: u32 = 5;
const ITER: u32 = 6;
const SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);

fn query<R: Read + Seek>(
    pattern: u32,
    caller: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(CONNECTION, l, c);
    c.extend([
        W::LocalGet(NAMES),
        W::LocalGet(CONNECTION),
        W::LocalGet(pattern),
        W::Call(static_call(
            caller,
            NAME,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            l,
        )?),
        W::RefNull(NULL_REF),
        W::Call(virtual_call(
            jmx::builtin(jmx::Class::ServerConnection),
            "queryNames",
            "(Ljavax/management/ObjectName;Ljavax/management/QueryExp;)Ljava/util/Set;",
            l,
        )?),
        W::Call(virtual_call(SET, "addAll", "(Ljava/util/Collection;)Z", l)?),
        W::Drop,
    ]);
    Ok(())
}

pub(super) fn lookup<R: Read + Seek>(
    caller: u32,
    all: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let release = l.classes.target_release();
    let make = static_call(
        caller,
        FACTORY,
        "newPlatformMXBeanProxy",
        "(Ljavax/management/MBeanServerConnection;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;",
        l,
    )?;
    // Select the remote name without consulting (or creating) any local bean.
    // A memory manager can be registered under either domain type.
    // JDK 8 uses a property-list wildcard. More recent releases require
    // exactly the two keys type and name.
    let group_name = |ty: &str| {
        let filter = if release == 8 { "*" } else { "name=*" };
        format!("java.lang:type={ty},{filter}")
    };
    let pool = group_name("MemoryPool");
    let manager = group_name("MemoryManager");
    let gc = group_name("GarbageCollector");
    const GROUP: u32 = 7;
    c.push(W::Block(BlockType::Empty));
    for (contract, pattern, group) in [
        (ClassLoadingContract, "java.lang:type=ClassLoading", false),
        (CompilationContract, "java.lang:type=Compilation", false),
        (MemoryContract, "java.lang:type=Memory", false),
        (Standard, "java.lang:type=OperatingSystem", false),
        (Extended, "java.lang:type=OperatingSystem", false),
        (RuntimeContract, "java.lang:type=Runtime", false),
        (ThreadContract, "java.lang:type=Threading", false),
        (
            PlatformLoggingContract,
            "java.util.logging:type=Logging",
            false,
        ),
        (MemoryPoolContract, pool.as_str(), true),
        (BufferPoolContract, "java.nio:type=BufferPool,name=*", true),
        (MemoryManager, manager.as_str(), true),
        (Collector, gc.as_str(), true),
    ] {
        let ty = l
            .classes
            .load_builtin(Builtin::Language(LanguageClass::Management(contract)));
        c.extend([
            W::LocalGet(CONTRACT),
            W::Call(l.class_mirror(ty).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        if group && !all {
            let suffix = if release == 8 {
                " can have zero or more than one instances"
            } else {
                " can have more than one instance"
            };
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                W::Call(word(
                    &format!("{}{suffix}", contract.name().replace('/', ".")),
                    l,
                )),
                c,
            );
        } else {
            c.extend([W::Call(word(pattern, l)), W::LocalSet(PATTERN)]);
            if all && (group || release == 8) {
                c.extend([W::I32Const(1), W::LocalSet(GROUP)]);
            }
            if contract == MemoryManager {
                c.extend([W::Call(word(&gc, l)), W::LocalSet(EXTRA)]);
            }
            c.push(W::Br(1));
        }
        c.push(W::End);
    }
    nonnull(CONTRACT, l, c);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::IllegalArgumentException),
        [
            W::LocalGet(CONTRACT),
            W::Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
            W::Call(word(" is not a platform management interface", l)),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.push(W::End);
    if !all {
        c.extend([
            W::LocalGet(CONNECTION),
            W::LocalGet(PATTERN),
            W::LocalGet(CONTRACT),
            W::Call(make),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let add = thread_info::new_list(caller, RESULT, l, c)?;
    c.extend([W::LocalGet(GROUP), W::If(BlockType::Empty)]);
    let set = l.builtin_instance(SET);
    let init = l
        .construct(caller, &reference(SET, "<init>", "()V"), set, set)?
        .context("platform name set")?;
    c.extend([W::StructNewDefault(set), W::LocalTee(NAMES), W::Call(init)]);
    query(PATTERN, caller, l, c)?;
    c.extend([
        W::LocalGet(EXTRA),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    query(EXTRA, caller, l, c)?;
    c.push(W::End);
    if release > 8 {
        c.extend([
            W::LocalGet(NAMES),
            W::Call(virtual_call(SET, "isEmpty", "()Z", l)?),
            W::If(BlockType::Empty),
            W::Call(static_call(
                caller,
                Builtin::Collections(collections::Class::Collections),
                "emptyList",
                "()Ljava/util/List;",
                l,
            )?),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(NAMES),
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(RESULT),
        W::LocalGet(CONNECTION),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", l)?),
        W::Call(virtual_call(NAME, "getCanonicalName", STRING, l)?),
        W::LocalGet(CONTRACT),
        W::Call(make),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::Else,
        W::LocalGet(RESULT),
        W::LocalGet(CONNECTION),
        W::LocalGet(PATTERN),
        W::LocalGet(CONTRACT),
        W::Call(make),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(RESULT),
    ]);
    platform_logging::finish_collection(caller, "List", l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

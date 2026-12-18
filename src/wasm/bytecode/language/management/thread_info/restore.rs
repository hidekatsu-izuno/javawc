//! Restore JMX thread snapshots without consulting the live scheduler.
use super::super::composite::{DATA, SCHEMA, TEMP, TYPE, frame, reject_if};
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, documents::nonnull, instant::static_call};

// Slot 0 is also used as the current frame by composite::frame (scratch 1,2,4).
const ROOT: u32 = 3;
const OBJECT: u32 = 5;
const INPUT: u32 = 6;
const OUTPUT: u32 = 7;
const NESTED: u32 = 8;
const VERSION: u32 = 9;
const INDEX: u32 = 10;
const LENGTH: u32 = 11;
const ARRAY: Builtin = jmx::builtin(jmx::Class::Open(jmx::openmbean::Class::ArrayType));
const LOCK_FROM: &str =
    "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/LockInfo;";

fn validate<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let release = linker.classes.target_release();
    let contains = virtual_call(TYPE, "containsKey", "(Ljava/lang/String;)Z", linker)?;
    let get = virtual_call(
        TYPE,
        "getType",
        "(Ljava/lang/String;)Ljavax/management/openmbean/OpenType;",
        linker,
    )?;
    let equals = virtual_call(jmx::SIMPLE_TYPE, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let dimension = virtual_call(ARRAY, "getDimension", "()I", linker)?;
    let element = virtual_call(
        ARRAY,
        "getElementOpenType",
        "()Ljavax/management/openmbean/OpenType;",
        linker,
    )?;
    let array = HeapType::Concrete(linker.classes.load_builtin(ARRAY));
    let composite = HeapType::Concrete(linker.classes.load_builtin(TYPE));
    code.extend([
        W::LocalGet(ROOT),
        W::Call(virtual_call(
            DATA,
            "getCompositeType",
            "()Ljavax/management/openmbean/CompositeType;",
            linker,
        )?),
        W::LocalSet(SCHEMA),
        W::I32Const(5),
        W::LocalSet(VERSION),
    ]);
    nonnull(SCHEMA, linker, code);
    for (version, keys) in [
        (
            6,
            &["lockInfo", "lockedMonitors", "lockedSynchronizers"][..],
        ),
        (9, &["daemon", "priority"][..]),
    ] {
        if version > release {
            continue;
        }
        for (i, key) in keys.iter().enumerate() {
            code.extend([
                W::LocalGet(SCHEMA),
                W::Call(word(key, linker)),
                W::Call(contains),
            ]);
            if i > 0 {
                code.push(if release == 8 { W::I32And } else { W::I32Or });
            }
        }
        code.extend([
            W::If(BlockType::Empty),
            W::I32Const(version as i32),
            W::LocalSet(VERSION),
            W::End,
        ]);
    }

    // Branch out on the first mismatched field, including the schema of
    // an empty array. Keep the outer schema available for the next field.
    let require = |local,
                   key: &str,
                   kind: &str,
                   depth,
                   linker: &mut Linker<R>,
                   code: &mut Vec<W<'static>>| {
        let slot = linker.object_constant(jmx::SIMPLE_TYPE, kind);
        code.extend([
            W::Call(linker.initialize(slot.owner)),
            W::GlobalGet(slot.index),
            W::LocalGet(local),
            W::Call(word(key, linker)),
            W::Call(get),
            W::Call(equals),
            W::I32Eqz,
            W::BrIf(depth),
        ]);
    };
    code.extend([W::Block(BlockType::Empty), W::Block(BlockType::Empty)]);
    for key in [
        "threadId",
        "blockedTime",
        "blockedCount",
        "waitedTime",
        "waitedCount",
        "lockOwnerId",
    ] {
        require(SCHEMA, key, "LONG", 0, linker, code);
    }
    for key in ["threadName", "threadState", "lockName", "lockOwnerName"] {
        require(SCHEMA, key, "STRING", 0, linker, code);
    }
    for key in ["suspended", "inNative"] {
        require(SCHEMA, key, "BOOLEAN", 0, linker, code);
    }
    if release >= 9 {
        code.extend([
            W::LocalGet(VERSION),
            W::I32Const(9),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        require(SCHEMA, "priority", "INTEGER", 1, linker, code);
        require(SCHEMA, "daemon", "BOOLEAN", 1, linker, code);
        code.push(W::End);
    }
    for key in [
        "stackTrace",
        "lockInfo",
        "lockedSynchronizers",
        "lockedMonitors",
    ] {
        let depth = u32::from(key != "stackTrace");
        if depth != 0 {
            code.extend([
                W::LocalGet(VERSION),
                W::I32Const(6),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
        }
        code.extend([
            W::LocalGet(SCHEMA),
            W::Call(word(key, linker)),
            W::Call(get),
        ]);
        if key != "lockInfo" {
            code.extend([
                W::LocalTee(NESTED),
                W::RefTestNonNull(array),
                W::I32Eqz,
                W::BrIf(depth),
                W::LocalGet(NESTED),
                W::Call(dimension),
                W::I32Const(1),
                W::I32Ne,
                W::BrIf(depth),
                W::LocalGet(NESTED),
                W::Call(element),
            ]);
        }
        code.extend([
            W::LocalTee(NESTED),
            W::RefTestNonNull(composite),
            W::I32Eqz,
            W::BrIf(depth),
        ]);
        if depth != 0 {
            require(NESTED, "className", "STRING", depth, linker, code);
            require(NESTED, "identityHashCode", "INTEGER", depth, linker, code);
        }
        if key == "lockedMonitors" {
            require(NESTED, "lockedStackDepth", "INTEGER", depth, linker, code);
            code.extend([
                W::LocalGet(NESTED),
                W::Call(word("lockedStackFrame", linker)),
                W::Call(get),
                W::LocalTee(NESTED),
                W::RefTestNonNull(composite),
                W::I32Eqz,
                W::BrIf(depth),
            ]);
        }
        if matches!(key, "stackTrace" | "lockedMonitors") {
            for key in ["className", "fileName", "methodName"] {
                require(NESTED, key, "STRING", depth, linker, code);
            }
            require(NESTED, "lineNumber", "INTEGER", depth, linker, code);
            require(NESTED, "nativeMethod", "BOOLEAN", depth, linker, code);
            if release >= 9 {
                code.extend([
                    W::LocalGet(VERSION),
                    W::I32Const(9),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                for key in ["moduleName", "moduleVersion", "classLoaderName"] {
                    require(NESTED, key, "STRING", depth + 1, linker, code);
                }
                code.push(W::End);
            }
        }
        if depth != 0 {
            code.push(W::End);
        }
    }
    code.extend([W::Br(1), W::End]);
    if release == 8 {
        code.push(W::I32Const(1));
        reject_if(
            Builtin::IllegalArgumentException,
            "Unexpected composite type for ThreadInfo",
            linker,
            code,
        );
    } else {
        for v in [5, 6, 9] {
            code.extend([W::LocalGet(VERSION), W::I32Const(v), W::I32Eq]);
            let version = if v == 9 { release as i32 } else { v };
            reject_if(
                Builtin::IllegalArgumentException,
                &format!("Unexpected composite type for ThreadInfo of version {version}"),
                linker,
                code,
            );
        }
    }
    code.push(W::End);
    Ok(())
}

pub(in super::super) fn read<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(0), W::LocalSet(ROOT)]);
    validate(linker, code)?;
    let info = linker.builtin_instance(INFO);
    let get = virtual_call(
        DATA,
        "get",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        linker,
    )?;
    let int = Builtin::Wrapper(Primitive::Int);
    let long = Builtin::Wrapper(Primitive::Long);
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    let unbox = virtual_call(int, "intValue", "()I", linker)?;
    let storage = linker.classes.load("[Ljava/lang/Object;")?;
    let input = linker
        .classes
        .load("[Ljavax/management/openmbean/CompositeData;")?;
    let storage = linker.classes.reference_array().unwrap_or(storage);
    let from_lock = static_call(caller, LOCK, "from", LOCK_FROM, linker)?;
    code.extend([W::StructNewDefault(info), W::LocalSet(OBJECT)]);
    let start = |code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(OBJECT),
            W::RefCastNonNull(HeapType::Concrete(info)),
        ])
    };
    let finish = |index, code: &mut Vec<W<'static>>| {
        code.push(W::StructSet {
            struct_type_index: info,
            field_index: index,
        })
    };
    let fetch = |key: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        code.extend([W::LocalGet(ROOT), W::Call(word(key, linker)), W::Call(get)])
    };
    for (index, key, target) in [
        (ID, "threadId", long),
        (NAME, "threadName", Builtin::String),
        (BLOCKED_TIME, "blockedTime", long),
        (BLOCKED_COUNT, "blockedCount", long),
        (WAITED_TIME, "waitedTime", long),
        (WAITED_COUNT, "waitedCount", long),
        (WAIT_LOCK_NAME, "lockName", Builtin::String),
        (OWNER_ID, "lockOwnerId", long),
        (OWNER_NAME, "lockOwnerName", Builtin::String),
        (STATUS, "threadState", Builtin::String),
        (SUSPENDED, "suspended", boolean),
        (IN_NATIVE, "inNative", boolean),
    ] {
        start(code);
        fetch(key, linker, code);
        let ty = linker.classes.load_builtin(target);
        linker.checked_cast(ty, TEMP, code);
        if target == long || target == boolean {
            nonnull(TEMP, linker, code);
            let (name, desc) = if target == long {
                ("longValue", "()J")
            } else {
                ("booleanValue", "()Z")
            };
            code.push(W::Call(virtual_call(target, name, desc, linker)?));
        } else if index == NAME {
            code.extend([W::LocalGet(TEMP), W::RefIsNull]);
            reject_if(
                Builtin::IllegalArgumentException,
                "Invalid composite data: Attribute threadName has null value",
                linker,
                code,
            );
        } else if index == STATUS {
            code.push(W::Call(static_call(
                caller,
                Builtin::ThreadState,
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/Thread$State;",
                linker,
            )?));
        }
        finish(index, code);
    }

    for (index, key, ty) in [
        (STACK, "stackTrace", "[Ljava/lang/StackTraceElement;"),
        (
            OWNED_MONITORS,
            "lockedMonitors",
            "[Ljava/lang/management/MonitorInfo;",
        ),
        (
            OWNED_SYNCHRONIZERS,
            "lockedSynchronizers",
            "[Ljava/lang/management/LockInfo;",
        ),
    ] {
        let array = linker.classes.load(ty)?;
        start(code);
        if index != STACK {
            code.extend([
                W::LocalGet(VERSION),
                W::I32Const(5),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: 0,
                },
                W::Else,
            ]);
        }
        fetch(key, linker, code);
        linker.checked_cast(input, TEMP, code);
        nonnull(TEMP, linker, code);
        code.extend([
            W::LocalTee(INPUT),
            W::RefCastNonNull(HeapType::Concrete(storage)),
            W::ArrayLen,
            W::LocalTee(LENGTH),
            W::ArrayNewDefault(array),
            W::LocalSet(OUTPUT),
            W::I32Const(0),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(LENGTH),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(OUTPUT),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
            W::LocalGet(INPUT),
            W::RefCastNonNull(HeapType::Concrete(storage)),
            W::LocalGet(INDEX),
            W::ArrayGet(storage),
        ]);
        match index {
            STACK => {
                code.push(W::LocalSet(0));
                nonnull(0, linker, code);
                frame(caller, get, unbox, linker, code)?;
            }
            OWNED_MONITORS => code.push(W::Call(static_call(
                caller,
                HELD,
                "from",
                "(Ljavax/management/openmbean/CompositeData;)Ljava/lang/management/MonitorInfo;",
                linker,
            )?)),
            _ => code.push(W::Call(from_lock)),
        }
        code.extend([
            W::ArraySet(array),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(OUTPUT),
        ]);
        if index != STACK {
            code.push(W::End);
        }
        finish(index, code);
        if index == STACK {
            start(code);
            code.extend([
                W::LocalGet(VERSION),
                W::I32Const(5),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            legacy_lock(caller, info, storage, linker, code)?;
            code.push(W::Else);
            fetch("lockInfo", linker, code);
            let data = linker.classes.load_builtin(DATA);
            linker.checked_cast(data, TEMP, code);
            code.extend([W::Call(from_lock), W::End]);
            finish(WAIT_LOCK, code);
        }
    }
    if linker.classes.target_release() >= 9 {
        for (index, key, ty, default, method) in [
            (
                DAEMON,
                "daemon",
                boolean,
                0,
                virtual_call(boolean, "booleanValue", "()Z", linker)?,
            ),
            (PRIORITY, "priority", int, 5, unbox),
        ] {
            start(code);
            code.extend([
                W::LocalGet(VERSION),
                W::I32Const(9),
                W::I32Eq,
                W::If(BlockType::Result(ValType::I32)),
            ]);
            fetch(key, linker, code);
            let class = linker.classes.load_builtin(ty);
            linker.checked_cast(class, TEMP, code);
            nonnull(TEMP, linker, code);
            code.extend([W::Call(method), W::Else, W::I32Const(default), W::End]);
            finish(index, code);
        }
    }
    code.push(W::LocalGet(OBJECT));
    let mut locals = vec![PAYLOAD; 8];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}

fn legacy_lock<R: Read + Seek>(
    caller: u32,
    info: u32,
    storage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let split = virtual_call(
        Builtin::String,
        "split",
        "(Ljava/lang/String;)[Ljava/lang/String;",
        linker,
    )?;
    let parse = static_call(
        caller,
        Builtin::Wrapper(Primitive::Int),
        "parseInt",
        "(Ljava/lang/String;I)I",
        linker,
    )?;
    field(info, WAIT_LOCK_NAME, OBJECT, code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(TEMP),
        W::Call(word("@", linker)),
        W::Call(split),
        W::LocalTee(INPUT),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::ArrayLen,
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for idx in [0, 1] {
        code.extend([
            W::LocalGet(INPUT),
            W::RefCastNonNull(HeapType::Concrete(storage)),
            W::I32Const(idx),
            W::ArrayGet(storage),
        ]);
    }
    code.extend([
        W::I32Const(16),
        W::Call(parse),
        W::StructNew(linker.builtin_instance(LOCK)),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
    ]);
    Ok(())
}

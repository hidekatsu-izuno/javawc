//! Java thread-local storage keyed by weak, identity-only objects.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    java::classfile::{FINAL, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{
        Body, collections,
        documents::{field, nonnull},
        exceptions::{Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        sam::Sam,
    },
};

use super::{INHERITABLE_LOCALS, THREAD_LOCALS, cast, set, store};

const KEY: u32 = 0;
const SUPPLIER: u32 = 1;
const OWNER: u32 = 0;
const MAP: Builtin = Builtin::Collections(collections::Class::WeakHashMap);
const OBJECT: &str = "()Ljava/lang/Object;";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const STORE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    ThreadLocal,
    Inheritable,
    Supplied,
    Key,
}

impl Class {
    pub(in crate::wasm::bytecode) const ALL: [Self; 4] = [
        Self::ThreadLocal,
        Self::Inheritable,
        Self::Supplied,
        Self::Key,
    ];

    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Self::ThreadLocal => "java/lang/ThreadLocal",
            Self::Inheritable => "java/lang/InheritableThreadLocal",
            Self::Supplied => "java/lang/ThreadLocal$SuppliedThreadLocal",
            Self::Key => "javawc/internal/ThreadLocalKey",
        }
    }

    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            Self::ThreadLocal | Self::Key => Builtin::Object,
            Self::Inheritable | Self::Supplied => Builtin::ThreadLocal(Self::ThreadLocal),
        }
    }

    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        match self {
            Self::ThreadLocal | Self::Inheritable => PUBLIC,
            Self::Supplied | Self::Key => FINAL,
        }
    }

    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        match self {
            Self::ThreadLocal | Self::Supplied | Self::Key => &[PAYLOAD],
            Self::Inheritable => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Get,
    Set,
    Remove,
    InitialValue(bool),
    WithInitial,
    ChildValue,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] owner, name, descriptor => Self;
        (Class::ThreadLocal | Class::Inheritable, "<init>", "()V") => Self::Init(owner == Class::Inheritable),
        (Class::ThreadLocal, "get", OBJECT) => Self::Get,
        (Class::ThreadLocal, "set", "(Ljava/lang/Object;)V") => Self::Set,
        (Class::ThreadLocal, "remove", "()V") => Self::Remove,
        (Class::ThreadLocal | Class::Supplied, "initialValue", OBJECT) => Self::InitialValue(owner == Class::Supplied),
        (Class::ThreadLocal, "withInitial", "(Ljava/util/function/Supplier;)Ljava/lang/ThreadLocal;") => Self::WithInitial,
        (Class::Inheritable, "childValue", LOOKUP) => Self::ChildValue,
    }

    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Self::InitialValue(_) | Self::ChildValue => PROTECTED,
            Self::WithInitial => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(inheritable) => {
                attach_key(class, 0, inheritable, linker, &mut code);
                Vec::new()
            }
            Self::InitialValue(false) => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::ChildValue => {
                code.push(W::LocalGet(1));
                Vec::new()
            }
            Self::InitialValue(true) => {
                let supplier = Builtin::Sam(
                    Sam::by_name("java/util/function/Supplier").expect("Supplier interface"),
                );
                let get = virtual_call(class, supplier, "get", OBJECT, linker)?;
                field(class, SUPPLIER, 0, &mut code);
                code.push(W::Call(get));
                Vec::new()
            }
            Self::WithInitial => {
                nonnull(0, linker, &mut code);
                // Another image may be the first to call get() on this key.
                linker.publish_shared_object(0, &mut code);
                let supplied = linker.builtin_instance(Builtin::ThreadLocal(Class::Supplied));
                code.extend([
                    W::RefNull(NULL_REF),
                    W::LocalGet(0),
                    W::StructNew(supplied),
                    W::LocalSet(1),
                ]);
                attach_key(supplied, 1, false, linker, &mut code);
                code.push(W::LocalGet(1));
                vec![PAYLOAD]
            }
            Self::Get => {
                get(class, linker, &mut code)?;
                vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Set => {
                let thread = linker.classes.load_builtin(Builtin::Thread);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(2)]);
                let slot = Slot::current(class, 4, linker, &mut code);
                writable_map(class, thread, 2, 3, slot, linker, &mut code)?;
                linker.publish_shared_object(1, &mut code);
                code.push(W::LocalGet(3));
                field(class, KEY, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(class, MAP, "put", STORE, linker)?),
                    W::Drop,
                ]);
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Remove => {
                let thread = linker.classes.load_builtin(Builtin::Thread);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(1)]);
                Slot::current(class, 2, linker, &mut code).read(thread, 1, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                ]);
                field(class, KEY, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(class, MAP, "remove", LOOKUP, linker)?),
                    W::Drop,
                    W::End,
                ]);
                vec![PAYLOAD, ValType::I32]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn attach_key<R: Read + Seek>(
    class: u32,
    receiver: u32,
    inheritable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let key = linker.builtin_instance(Builtin::ThreadLocal(Class::Key));
    if inheritable {
        // Thread construction can call this owner's childValue in another image.
        linker.publish_shared_object(receiver, code);
    }
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        if inheritable {
            W::LocalGet(receiver)
        } else {
            W::RefNull(NULL_REF)
        },
        W::StructNew(key),
        set(class, KEY),
    ]);
}

fn get<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const THREAD: u32 = 1;
    const VALUES: u32 = 2;
    const VALUE: u32 = 3;
    const INHERITABLE: u32 = 4;

    let thread = linker.classes.load_builtin(Builtin::Thread);
    let lookup = virtual_call(class, MAP, "get", LOOKUP, linker)?;
    let contains = virtual_call(class, MAP, "containsKey", "(Ljava/lang/Object;)Z", linker)?;
    let initial = virtual_call(
        class,
        Builtin::ThreadLocal(Class::ThreadLocal),
        "initialValue",
        OBJECT,
        linker,
    )?;
    let put = virtual_call(class, MAP, "put", STORE, linker)?;
    code.extend([W::Call(linker.current_thread()), W::LocalSet(THREAD)]);
    let slot = Slot::current(class, INHERITABLE, linker, code);
    slot.read(thread, THREAD, code);
    code.extend([
        W::LocalTee(VALUES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUES),
    ]);
    field(class, KEY, 0, code);
    code.extend([
        W::Call(lookup),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::LocalGet(VALUES),
    ]);
    field(class, KEY, 0, code);
    code.extend([
        W::Call(contains),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(0),
        W::Call(initial),
        W::LocalSet(VALUE),
    ]);
    // The initializer can allocate or change this thread's storage itself.
    writable_map(class, thread, THREAD, VALUES, slot, linker, code)?;
    linker.publish_shared_object(VALUE, code);
    code.push(W::LocalGet(VALUES));
    field(class, KEY, 0, code);
    code.extend([
        W::LocalGet(VALUE),
        W::Call(put),
        W::Drop,
        W::LocalGet(VALUE),
    ]);
    Ok(())
}

fn writable_map<R: Read + Seek>(
    caller: u32,
    thread: u32,
    owner: u32,
    values: u32,
    slot: Slot,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let map_class = linker.classes.load_builtin(MAP);
    let map = linker.builtin_instance(MAP);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: MAP.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            map_class,
            map_class,
        )?
        .expect("WeakHashMap constructor");
    slot.read(thread, owner, code);
    code.extend([
        W::LocalTee(values),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(map),
        W::LocalTee(values),
        W::Call(init),
    ]);
    slot.write(thread, owner, values, code);
    code.push(W::End);
    Ok(())
}

#[derive(Clone, Copy)]
enum Slot {
    Current(u32),
    Inheritable,
}

impl Slot {
    fn current<R: Read + Seek>(
        class: u32,
        inheritable: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Self {
        let key = linker.builtin_instance(Builtin::ThreadLocal(Class::Key));
        field(class, KEY, 0, code);
        code.extend([
            cast(key),
            W::StructGet {
                struct_type_index: key,
                field_index: OWNER,
            },
            W::RefIsNull,
            W::I32Eqz,
            W::LocalSet(inheritable),
        ]);
        Self::Current(inheritable)
    }

    fn read(self, thread: u32, owner: u32, code: &mut Vec<W<'static>>) {
        if let Self::Current(inheritable) = self {
            code.extend([W::LocalGet(inheritable), W::If(BlockType::Result(PAYLOAD))]);
            field(thread, INHERITABLE_LOCALS, owner, code);
            code.push(W::Else);
            field(thread, THREAD_LOCALS, owner, code);
            code.push(W::End);
        } else {
            field(thread, INHERITABLE_LOCALS, owner, code);
        }
    }

    fn write(self, thread: u32, owner: u32, values: u32, code: &mut Vec<W<'static>>) {
        if let Self::Current(inheritable) = self {
            code.extend([W::LocalGet(inheritable), W::If(BlockType::Empty)]);
            store(thread, owner, INHERITABLE_LOCALS, W::LocalGet(values), code);
            code.push(W::Else);
            store(thread, owner, THREAD_LOCALS, W::LocalGet(values), code);
            code.push(W::End);
        } else {
            store(thread, owner, INHERITABLE_LOCALS, W::LocalGet(values), code);
        }
    }
}

pub(super) fn inherit<R: Read + Seek>(
    thread: u32,
    parent: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let entries = first;
    let entry = first + 1;
    let key = first + 2;
    let owner = first + 3;
    let value = first + 4;
    let values = first + 5;
    let index = first + 6;

    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let key_type = linker.builtin_instance(Builtin::ThreadLocal(Class::Key));
    let set = Builtin::Collections(collections::Class::Set);
    let pair = Builtin::Collections(collections::Class::MapEntry);
    let entry_set = virtual_call(thread, MAP, "entrySet", "()Ljava/util/Set;", linker)?;
    let to_array = virtual_call(thread, set, "toArray", "()[Ljava/lang/Object;", linker)?;
    let get_key = virtual_call(thread, pair, "getKey", OBJECT, linker)?;
    let get_value = virtual_call(thread, pair, "getValue", OBJECT, linker)?;
    let child_value = virtual_call(
        thread,
        Builtin::ThreadLocal(Class::Inheritable),
        "childValue",
        LOOKUP,
        linker,
    )?;
    let put = virtual_call(thread, MAP, "put", STORE, linker)?;

    field(thread, INHERITABLE_LOCALS, parent, code);
    code.extend([
        W::LocalTee(entries),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(entries),
        W::Call(entry_set),
        W::Call(to_array),
        W::LocalSet(entries),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(entries),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(entries),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalTee(entry),
        W::Call(get_key),
        W::LocalTee(key),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(key_type, OWNER, key, code);
    code.extend([
        W::LocalTee(owner),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(owner),
        W::LocalGet(entry),
        W::Call(get_value),
        W::Call(child_value),
        W::LocalSet(value),
    ]);
    writable_map(thread, thread, 0, values, Slot::Inheritable, linker, code)?;
    linker.publish_shared_object(value, code);
    code.extend([
        W::LocalGet(values),
        W::LocalGet(key),
        W::LocalGet(value),
        W::Call(put),
        W::Drop,
        W::End,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn virtual_call<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .virtual_call(caller, &target, owner.is_interface())?
        .0)
}

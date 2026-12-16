//! Bound-property listener registration, snapshots and virtual notification.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections, documents::nonnull, link::NULL_REF};
use wasm_encoder::BlockType;

const SUPPORT: Builtin = Builtin::Beans(PropertyChangeSupport);
const PROXY: Builtin = Builtin::Beans(PropertyChangeListenerProxy);
const EVENT_PROXY: Builtin = Builtin::Beans(EventListenerProxy);
const EVENT: Builtin = Builtin::Beans(PropertyChangeEvent);
const INDEXED_EVENT: Builtin = Builtin::Beans(IndexedPropertyChangeEvent);
const LISTENER: Builtin = Builtin::Beans(PropertyChangeListener);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const ENTRY: Builtin = Builtin::Collections(collections::Class::MapEntry);

const SOURCE: u32 = 0;
const GROUPS: u32 = 1;
const DELEGATE: u32 = 0;
const PROPERTY: u32 = 1;
const INDEX: u32 = 5;

const FIRE: &str = "(Ljava/beans/PropertyChangeEvent;)V";
const LISTENER_ARG: &str = "(Ljava/beans/PropertyChangeListener;)V";
const NAMED_ARG: &str = "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V";
const LISTENER_GET: &str = "()Ljava/util/EventListener;";
const LISTENERS: &str = "()[Ljava/beans/PropertyChangeListener;";
const NAMED_LISTENERS: &str = "(Ljava/lang/String;)[Ljava/beans/PropertyChangeListener;";
const LISTENER_ARRAY: &str = "[Ljava/beans/PropertyChangeListener;";
const OBJECT_CHANGE: &str = "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V";
const INT_CHANGE: &str = "(Ljava/lang/String;II)V";
const BOOL_CHANGE: &str = "(Ljava/lang/String;ZZ)V";
const OBJECT_INDEXED: &str = "(Ljava/lang/String;ILjava/lang/Object;Ljava/lang/Object;)V";
const INT_INDEXED: &str = "(Ljava/lang/String;III)V";
const BOOL_INDEXED: &str = "(Ljava/lang/String;IZZ)V";
const INDEXED_INIT: &str =
    "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;I)V";
const EVENT_INIT: &str =
    "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V";
const MAP_GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const EVENT_LISTENER_ARG: &str = "(Ljava/util/EventListener;)V";
const HAS_NEXT: &str = "()Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    ProxyInit(bool),
    ProxyListener,
    ProxyName,
    ProxyFire(bool),
    IndexedInit,
    Index,
    Edit(bool, bool),
    List(bool),
    Has,
    Change(bool, Option<Primitive>),
    Notify,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (PropertyChangeSupport, "<init>", SET_OBJECT) => Self::Init,
        (EventListenerProxy, "<init>", EVENT_LISTENER_ARG) => Self::ProxyInit(false),
        (PropertyChangeListenerProxy, "<init>", NAMED_ARG) => Self::ProxyInit(true),
        (EventListenerProxy, "getListener", LISTENER_GET) => Self::ProxyListener,
        (VetoableChangeListenerProxy, "<init>", "(Ljava/lang/String;Ljava/beans/VetoableChangeListener;)V") => Self::ProxyInit(true),
        (VetoableChangeListenerProxy, "vetoableChange", FIRE) => Self::ProxyFire(true),
        (PropertyChangeListenerProxy | VetoableChangeListenerProxy, "getPropertyName", GET_STRING) => Self::ProxyName,
        (PropertyChangeListenerProxy, "propertyChange", FIRE) => Self::ProxyFire(false),
        (IndexedPropertyChangeEvent, "<init>", INDEXED_INIT) => Self::IndexedInit,
        (IndexedPropertyChangeEvent, "getIndex", "()I") => Self::Index,
        (PropertyChangeSupport, "addPropertyChangeListener" | "removePropertyChangeListener", LISTENER_ARG | NAMED_ARG) =>
            Self::Edit(name == "addPropertyChangeListener", descriptor == NAMED_ARG),
        (PropertyChangeSupport, "getPropertyChangeListeners", LISTENERS | NAMED_LISTENERS) =>
            Self::List(descriptor == NAMED_LISTENERS),
        (PropertyChangeSupport, "hasListeners", "(Ljava/lang/String;)Z") => Self::Has,
        (PropertyChangeSupport, "firePropertyChange", FIRE) => Self::Notify,
        (PropertyChangeSupport, "firePropertyChange", OBJECT_CHANGE | INT_CHANGE | BOOL_CHANGE) =>
            Self::Change(false, if descriptor == INT_CHANGE { Some(Primitive::Int) } else if descriptor == BOOL_CHANGE { Some(Primitive::Boolean) } else { None }),
        (PropertyChangeSupport, "fireIndexedPropertyChange", OBJECT_INDEXED | INT_INDEXED | BOOL_INDEXED) =>
            Self::Change(true, if descriptor == INT_INDEXED { Some(Primitive::Int) } else if descriptor == BOOL_INDEXED { Some(Primitive::Boolean) } else { None }),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                nonnull(1, linker, code);
                code.extend(set(class, SOURCE, W::LocalGet(1)));
                construct(class, MAP, "()V", 2, [], linker, code)?;
                code.extend(set(class, GROUPS, W::LocalGet(2)));
                return Ok(vec![PAYLOAD]);
            }
            Self::ProxyInit(named) => {
                code.extend(set(class, DELEGATE, W::LocalGet(if named { 2 } else { 1 })));
                if named {
                    code.extend(set(class, PROPERTY, W::LocalGet(1)));
                }
            }
            Self::ProxyListener => code.extend(get(class, DELEGATE, 0)),
            Self::ProxyName => code.extend(get(class, PROPERTY, 0)),
            Self::ProxyFire(veto) => {
                let (owner, name) = if veto {
                    (
                        Builtin::BeanContext(
                            crate::wasm::bytecode::beancontext::Class::VetoableChangeListener,
                        ),
                        "vetoableChange",
                    )
                } else {
                    (LISTENER, "propertyChange")
                };
                proxy_listener(code, 0, linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(owner, name, FIRE, linker)?),
                ]);
            }
            Self::IndexedInit => {
                let parent = linker.classes.load_builtin(EVENT);
                let constructor = linker
                    .construct(
                        class,
                        &reference(EVENT, "<init>", EVENT_INIT),
                        parent,
                        class,
                    )?
                    .expect("PropertyChangeEvent constructor");
                code.extend((0..=4).map(W::LocalGet));
                code.push(W::Call(constructor));
                code.extend(set(class, INDEX, W::LocalGet(5)));
            }
            Self::Index => code.extend(get(class, INDEX, 0)),
            Self::Edit(add, named) => return edit(class, add, named, linker, code),
            Self::List(true) => return named_snapshot(class, linker, code),
            Self::List(false) => return all_snapshots(class, linker, code),
            Self::Has => {
                read_group(class, W::RefNull(NULL_REF), linker, code)?;
                code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
                read_group(class, W::LocalGet(1), linker, code)?;
                code.extend([W::RefIsNull, W::I32Eqz, W::Else, W::I32Const(1), W::End]);
            }
            Self::Change(indexed, primitive) => {
                return change(class, indexed, primitive, linker, code);
            }
            Self::Notify => return notify(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn proxy_listener<R: Read + Seek>(
    code: &mut Vec<W<'static>>,
    local: u32,
    linker: &mut Linker<R>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(
            EVENT_PROXY,
            "getListener",
            LISTENER_GET,
            linker,
        )?),
    ]);
    Ok(())
}

fn edit<R: Read + Seek>(
    class: u32,
    add: bool,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, listener) = if named { (1, 2) } else { (2, 1) };
    const PREVIOUS: u32 = 3;
    const NEXT: u32 = 4;
    const LENGTH: u32 = 5;
    const INDEX: u32 = 6;
    let proxy = linker.classes.load_builtin(PROXY);
    let method = if add {
        "addPropertyChangeListener"
    } else {
        "removePropertyChangeListener"
    };
    let array = linker.classes.load(LISTENER_ARRAY)?;
    return_if_null(listener, code);
    if named {
        return_if_null(name, code);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(listener),
            W::RefTestNonNull(HeapType::Concrete(proxy)),
            W::I32Eqz,
            W::BrIf(1),
        ]);
        proxy_listener(code, listener, linker)?;
        code.extend([W::LocalSet(listener), W::Br(0), W::End, W::End]);
        return_if_null(listener, code);
    } else {
        let property = virtual_call(PROXY, "getPropertyName", GET_STRING, linker)?;
        let delegate = virtual_call(SUPPORT, method, NAMED_ARG, linker)?;
        code.extend([
            W::LocalGet(listener),
            W::RefTestNonNull(HeapType::Concrete(proxy)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(listener),
            W::Call(property),
        ]);
        proxy_listener(code, listener, linker)?;
        code.extend([W::Call(delegate), W::Return, W::End]);
    }
    if add {
        read_group(class, W::LocalGet(name), linker, code)?;
        code.extend([
            W::LocalTee(PREVIOUS),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(PREVIOUS),
            cast(array),
            W::ArrayLen,
            W::End,
            W::LocalSet(LENGTH),
            W::LocalGet(LENGTH),
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(array),
            W::LocalSet(NEXT),
            W::LocalGet(LENGTH),
            W::If(BlockType::Empty),
        ]);
        copy(
            array,
            NEXT,
            [W::I32Const(0)],
            PREVIOUS,
            [W::I32Const(0)],
            [W::LocalGet(LENGTH)],
            code,
        );
        code.extend([
            W::End,
            W::LocalGet(NEXT),
            cast(array),
            W::LocalGet(LENGTH),
            W::LocalGet(listener),
            W::ArraySet(array),
        ]);
        put(class, name, NEXT, linker, code)?;
    } else {
        let equals = virtual_call(Builtin::Object, "equals", EQUALS, linker)?;
        code.push(W::Loop(BlockType::Empty));
        read_group(class, W::LocalGet(name), linker, code)?;
        code.push(W::LocalSet(PREVIOUS));
        return_if_null(PREVIOUS, code);
        code.extend([
            W::LocalGet(PREVIOUS),
            cast(array),
            W::ArrayLen,
            W::LocalSet(LENGTH),
            W::I32Const(0),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(LENGTH),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(listener),
            W::LocalGet(PREVIOUS),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::Call(equals),
            W::BrIf(1),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
        // equals can reenter the support or yield to another Java thread.
        read_group(class, W::LocalGet(name), linker, code)?;
        code.extend([
            W::LocalGet(PREVIOUS),
            W::RefEq,
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(LENGTH),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(LENGTH),
            W::If(BlockType::Empty),
            W::LocalGet(LENGTH),
            W::ArrayNewDefault(array),
            W::LocalSet(NEXT),
        ]);
        copy(
            array,
            NEXT,
            [W::I32Const(0)],
            PREVIOUS,
            [W::I32Const(0)],
            [W::LocalGet(INDEX)],
            code,
        );
        copy(
            array,
            NEXT,
            [W::LocalGet(INDEX)],
            PREVIOUS,
            [W::LocalGet(INDEX), W::I32Const(1), W::I32Add],
            [W::LocalGet(LENGTH), W::LocalGet(INDEX), W::I32Sub],
            code,
        );
        put(class, name, NEXT, linker, code)?;
        code.push(W::Else);
        code.extend(get(class, GROUPS, 0));
        code.extend([
            W::LocalGet(name),
            W::Call(virtual_call(MAP, "remove", MAP_GET, linker)?),
            W::Drop,
            W::End,
            W::End,
        ]);
    }
    let temporaries = [PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];
    Ok(std::iter::repeat_n(PAYLOAD, usize::from(!named))
        .chain(temporaries)
        .collect())
}

fn return_if_null(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
}

fn read_group<R: Read + Seek>(
    class: u32,
    name: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, GROUPS, 0));
    code.extend([name, W::Call(virtual_call(MAP, "get", MAP_GET, linker)?)]);
    Ok(())
}

fn put<R: Read + Seek>(
    class: u32,
    name: u32,
    listeners: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, GROUPS, 0));
    code.extend([
        W::LocalGet(name),
        W::LocalGet(listeners),
        W::Call(virtual_call(MAP, "put", MAP_PUT, linker)?),
        W::Drop,
    ]);
    Ok(())
}

fn copy(
    array: u32,
    target: u32,
    target_offset: impl IntoIterator<Item = W<'static>>,
    source: u32,
    source_offset: impl IntoIterator<Item = W<'static>>,
    count: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(target), cast(array)]);
    code.extend(target_offset);
    code.extend([W::LocalGet(source), cast(array)]);
    code.extend(source_offset);
    code.extend(count);
    code.push(W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    });
}

fn named_snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load(LISTENER_ARRAY)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Return,
        W::End,
    ]);
    read_group(class, W::LocalGet(1), linker, code)?;
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Else,
        W::LocalGet(2),
        W::Call(linker.object_clone()),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn all_snapshots<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 1;
    const CURSOR: u32 = 2;
    const ENTRY_LOCAL: u32 = 3;
    const KEY: u32 = 4;
    const LISTENERS_LOCAL: u32 = 5;
    const WRAPPED: u32 = 6;
    const LISTENER_LOCAL: u32 = 7;
    const OFFSET: u32 = 8;
    let array = linker.classes.load(LISTENER_ARRAY)?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    construct(class, LIST, "()V", RESULT, [], linker, code)?;
    read_group(class, W::RefNull(NULL_REF), linker, code)?;
    code.extend([W::LocalSet(LISTENERS_LOCAL)]);
    for_each(
        array,
        LISTENERS_LOCAL,
        OFFSET,
        [
            W::LocalGet(RESULT),
            W::LocalGet(LISTENERS_LOCAL),
            cast(array),
            W::LocalGet(OFFSET),
            W::ArrayGet(array),
            W::Call(add),
            W::Drop,
        ],
        code,
    );
    code.extend(get(class, GROUPS, 0));
    code.extend([
        W::Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", linker)?),
        W::Call(virtual_call(
            SET,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(ITERATOR, "hasNext", HAS_NEXT, linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(ITERATOR, "next", GET_OBJECT, linker)?),
        W::LocalTee(ENTRY_LOCAL),
        W::Call(virtual_call(ENTRY, "getKey", GET_OBJECT, linker)?),
        W::LocalTee(KEY),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(ENTRY_LOCAL),
        W::Call(virtual_call(ENTRY, "getValue", GET_OBJECT, linker)?),
        W::LocalSet(LISTENERS_LOCAL),
    ]);
    let mut add_proxy = Vec::new();
    add_proxy.extend([
        W::LocalGet(LISTENERS_LOCAL),
        cast(array),
        W::LocalGet(OFFSET),
        W::ArrayGet(array),
        W::LocalSet(LISTENER_LOCAL),
    ]);
    construct(
        class,
        PROXY,
        NAMED_ARG,
        WRAPPED,
        [KEY, LISTENER_LOCAL],
        linker,
        &mut add_proxy,
    )?;
    add_proxy.extend([
        W::LocalGet(RESULT),
        W::LocalGet(WRAPPED),
        W::Call(add),
        W::Drop,
    ]);
    for_each(array, LISTENERS_LOCAL, OFFSET, add_proxy, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(virtual_call(
            LIST,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn change<R: Read + Seek>(
    class: u32,
    indexed: bool,
    primitive: Option<Primitive>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let old = if indexed { 3 } else { 2 };
    let new = old + 1;
    if let Some(primitive) = primitive {
        let box_value = match primitive {
            Primitive::Int => "(I)Ljava/lang/Integer;",
            Primitive::Boolean => "(Z)Ljava/lang/Boolean;",
            _ => unreachable!("bound property primitive"),
        };
        let box_value = call(
            OBJECT,
            Builtin::Wrapper(primitive),
            "valueOf",
            box_value,
            linker,
        )?;
        let forward = if indexed {
            "fireIndexedPropertyChange"
        } else {
            "firePropertyChange"
        };
        let descriptor = if indexed {
            OBJECT_INDEXED
        } else {
            OBJECT_CHANGE
        };
        code.extend([
            W::LocalGet(old),
            W::LocalGet(new),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        code.extend((0..old).map(W::LocalGet));
        for value in [old, new] {
            code.extend([W::LocalGet(value), W::Call(box_value)]);
        }
        code.extend([
            W::Call(virtual_call(SUPPORT, forward, descriptor, linker)?),
            W::End,
        ]);
        return Ok(Vec::new());
    }
    equal_values(old, new, linker, code)?;
    let event = linker.builtin_instance(if indexed { INDEXED_EVENT } else { EVENT });
    code.push(W::LocalGet(0));
    code.extend(get(class, SOURCE, 0));
    code.extend([
        W::LocalGet(1),
        W::LocalGet(old),
        W::LocalGet(new),
        W::RefNull(NULL_REF),
    ]);
    if indexed {
        code.push(W::LocalGet(2));
    }
    code.extend([
        W::StructNew(event),
        W::Call(virtual_call(SUPPORT, "firePropertyChange", FIRE, linker)?),
    ]);
    Ok(Vec::new())
}

fn equal_values<R: Read + Seek>(
    old: u32,
    new: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(old),
        W::RefIsNull,
        W::LocalGet(new),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(old),
        W::LocalGet(new),
        W::Call(virtual_call(Builtin::Object, "equals", EQUALS, linker)?),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn notify<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OLD: u32 = 2;
    const NEW: u32 = 3;
    const NAME: u32 = 4;
    const COMMON: u32 = 5;
    const NAMED: u32 = 6;
    const INDEX: u32 = 7;
    let array = linker.classes.load(LISTENER_ARRAY)?;
    let notify = virtual_call(LISTENER, "propertyChange", FIRE, linker)?;
    nonnull(1, linker, code);
    for (method, descriptor, local) in [
        ("getOldValue", GET_OBJECT, OLD),
        ("getNewValue", GET_OBJECT, NEW),
    ] {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(EVENT, method, descriptor, linker)?),
            W::LocalSet(local),
        ]);
    }
    equal_values(OLD, NEW, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(EVENT, "getPropertyName", GET_STRING, linker)?),
        W::LocalSet(NAME),
    ]);
    read_group(class, W::RefNull(NULL_REF), linker, code)?;
    code.extend([
        W::LocalSet(COMMON),
        W::LocalGet(NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    read_group(class, W::LocalGet(NAME), linker, code)?;
    code.extend([W::LocalSet(NAMED), W::End]);
    for listeners in [COMMON, NAMED] {
        for_each(
            array,
            listeners,
            INDEX,
            [
                W::LocalGet(listeners),
                cast(array),
                W::LocalGet(INDEX),
                W::ArrayGet(array),
                W::LocalGet(1),
                W::Call(notify),
            ],
            code,
        );
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(super) fn for_each(
    array: u32,
    listeners: u32,
    index: u32,
    emit: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(listeners),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(listeners),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    code.extend(emit);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
}

pub(super) fn construct<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    receiver: u32,
    parameters: impl IntoIterator<Item = u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            caller,
            &reference(builtin, "<init>", descriptor),
            class,
            class,
        )?
        .expect("bound property Java constructor");
    code.extend([W::StructNewDefault(class), W::LocalTee(receiver)]);
    code.extend(parameters.into_iter().map(W::LocalGet));
    code.push(W::Call(init));
    Ok(())
}

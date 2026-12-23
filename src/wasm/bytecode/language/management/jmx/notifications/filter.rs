//! NotificationFilterSupport exposes its mutable type vector. The server
//! filter instead returns snapshots of its selected or deselected names.
use super::*;
use crate::wasm::bytecode::{
    collections,
    concat::word,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin},
    link::NULL_REF,
};
const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
const PREFIXES: u32 = 0;
// Match the two nullable lists on the wire. Normal construction allocates
// just one vector. A serialized list may also be shared outside the filter.
const SELECTED: u32 = 1;
const DESELECTED: u32 = 2;
const MEMBER: &str = "(Ljava/lang/Object;)Z";
const NULL: W<'static> = W::RefNull(NULL_REF);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    New(bool),
    Reference,
    Change,
    Attribute(bool),
    Type(bool),
    Types,
    Clear,
    Accept(bool),
    Name(bool),
    All(bool),
    Names(bool),
}

fn required<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(message, l)),
        c,
    );
    c.push(W::End);
}

fn vector<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, VECTOR, "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(1), W::Call(init)]);
    set(0, class, slot, W::LocalGet(1), c);
    Ok(())
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Attribute(enable) => {
                if enable {
                    required("The name cannot be null.", l, c);
                }
                change(class, PREFIXES, enable, l, c)?;
            }
            Self::Change => {
                nonnull(1, l, c);
                c.extend([
                    W::Call(word("jmx.attribute.change", l)),
                    W::LocalGet(1),
                    W::Call(virtual_call(builtin(Notification), "getType", STRING, l)?),
                    W::Call(l.string_equals()),
                    W::LocalGet(1),
                ]);
                let ty = l.classes.load_builtin(builtin(ChangeNotification));
                l.type_test(ty, c);
                c.extend([W::I32And, W::If(BlockType::Result(ValType::I32))]);
                field(class, PREFIXES, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        builtin(ChangeNotification),
                        "getAttributeName",
                        STRING,
                        l,
                    )?),
                    W::Call(virtual_call(VECTOR, "contains", MEMBER, l)?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Reference => {
                // Only delegate unregistrations for currently indexed names
                // require a callback. The index is shared with RelationService.
                let event = l.classes.load_builtin(builtin(ServerNotification));
                c.push(W::LocalGet(1));
                l.type_test(event, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::Call(word("JMX.mbean.unregistered", l)),
                    W::LocalGet(1),
                    W::Call(virtual_call(builtin(Notification), "getType", STRING, l)?),
                    W::Call(l.string_equals()),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                let contains = virtual_call(
                    Builtin::Collections(collections::Class::HashMap),
                    "containsKey",
                    MEMBER,
                    l,
                )?;
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        builtin(ServerNotification),
                        "getMBeanName",
                        "()Ljavax/management/ObjectName;",
                        l,
                    )?),
                    W::LocalTee(1),
                    W::Call(contains),
                ]);
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(contains),
                    W::I32Or,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::New(server) => {
                if server {
                    let (_, init) =
                        collections::constructor(class, builtin(FilterSupport), "()V", l)?;
                    c.extend([W::LocalGet(0), W::Call(init)]);
                    vector(class, SELECTED, l, c)?;
                    let enable = virtual_call(
                        builtin(FilterSupport),
                        "enableType",
                        "(Ljava/lang/String;)V",
                        l,
                    )?;
                    for kind in ["JMX.mbean.registered", "JMX.mbean.unregistered"] {
                        c.extend([W::LocalGet(0), W::Call(word(kind, l)), W::Call(enable)]);
                    }
                } else {
                    vector(class, PREFIXES, l, c)?;
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Types => field(class, PREFIXES, 0, c),
            Self::Clear => {
                field(class, PREFIXES, 0, c);
                c.push(W::Call(virtual_call(VECTOR, "clear", "()V", l)?));
            }
            Self::Type(enable) => {
                if enable {
                    required("The prefix cannot be null.", l, c);
                }
                change(class, PREFIXES, enable, l, c)?;
            }
            Self::All(enabled) => {
                let (active, inactive) = if enabled {
                    (DESELECTED, SELECTED)
                } else {
                    (SELECTED, DESELECTED)
                };
                vector(class, active, l, c)?;
                set(0, class, inactive, NULL, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Name(enable) => {
                required("Invalid parameter.", l, c);
                let (remove, add) = if enable {
                    (DESELECTED, SELECTED)
                } else {
                    (SELECTED, DESELECTED)
                };
                for (slot, insert) in [(remove, false), (add, true)] {
                    field(class, slot, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    change(class, slot, insert, l, c)?;
                    c.push(W::End);
                }
            }
            Self::Names(disabled) => {
                let (ty, copy) =
                    collections::constructor(class, VECTOR, "(Ljava/util/Collection;)V", l)?;
                let slot = if disabled { DESELECTED } else { SELECTED };
                field(class, slot, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    NULL,
                    W::Return,
                    W::End,
                    W::StructNewDefault(ty),
                    W::LocalTee(1),
                ]);
                field(class, slot, 0, c);
                c.extend([W::Call(copy), W::LocalGet(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Accept(true) => return server_accept(class, l, c),
            Self::Accept(false) => return prefix_accept(class, l, c),
        }
        Ok(vec![])
    }
}

fn change<R: Read + Seek>(
    class: u32,
    slot: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = Builtin::Collections(collections::Class::List);
    if add {
        field(class, slot, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(list, "contains", MEMBER, l)?),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    field(class, slot, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            list,
            if add { "add" } else { "remove" },
            MEMBER,
            l,
        )?),
        W::Drop,
    ]);
    Ok(())
}

fn server_accept<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    required("Invalid parameter.", l, c);
    // Unlike the superclass, this filter tests exact membership before
    // narrowing to MBeanServerNotification, even for user-defined types.
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(builtin(Notification), "getType", STRING, l)?),
        W::LocalSet(2),
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(FilterSupport),
            "getEnabledTypes",
            "()Ljava/util/Vector;",
            l,
        )?),
        W::LocalGet(2),
        W::Call(virtual_call(VECTOR, "contains", MEMBER, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    c.push(W::LocalGet(1));
    let id = l.classes.load_builtin(builtin(ServerNotification));
    l.checked_cast(id, 2, c);
    c.extend([
        W::Call(virtual_call(
            builtin(ServerNotification),
            "getMBeanName",
            "()Ljavax/management/ObjectName;",
            l,
        )?),
        W::LocalSet(2),
    ]);
    let list = Builtin::Collections(collections::Class::List);
    let contains = virtual_call(list, "contains", MEMBER, l)?;
    for slot in [SELECTED, DESELECTED] {
        field(class, slot, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(class, slot, 0, c);
        c.extend([W::LocalGet(2), W::Call(contains)]);
        if slot == DESELECTED {
            c.push(W::I32Eqz);
        }
        c.extend([W::Return, W::End]);
    }
    c.push(W::I32Const(0));
    Ok(vec![PAYLOAD])
}

fn prefix_accept<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(builtin(Notification), "getType", STRING, l)?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, PREFIXES, 0, c);
    c.extend([
        W::Call(virtual_call(
            VECTOR,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "next", OBJECT, l)?),
    ]);
    let string = l.classes.load_builtin(Builtin::String);
    l.checked_cast(string, 4, c);
    c.extend([
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD; 3])
}

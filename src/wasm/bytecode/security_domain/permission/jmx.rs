//! JMX permissions retain their Java names, original actions and parsed masks.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, management::*},
    bytecode::{collections, documents::nonnull, instant::static_call, standard},
};

const SERVER_MASK: u32 = 4;
const ACTIONS: u32 = 1;
const MASK: u32 = 2;
const MEMBER: u32 = 1;
const PARTS: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljavax/management/ObjectName;Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Basic(bool, bool),
    Init(bool),
    Actions,
    Hash(bool),
    Compare(bool, bool),
    Collection,
    Add,
    Contains,
    Elements,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (Class::MBeanTrustPermission | Class::MBeanServerPermission,"<init>",STRING | STRINGS)=>Self::Basic(class==Class::MBeanServerPermission,descriptor==STRINGS),
        (Class::MBeanPermission,"<init>",STRINGS | PARTS)=>Self::Init(descriptor==PARTS),
        (Class::MBeanPermission,"getActions",TEXT)=>Self::Actions,
        (Class::MBeanPermission | Class::MBeanServerPermission,"hashCode","()I")=>Self::Hash(class==Class::MBeanServerPermission),
        (Class::MBeanPermission | Class::MBeanServerPermission,"implies",IMPLIES)=>Self::Compare(class==Class::MBeanServerPermission,false),
        (Class::MBeanPermission | Class::MBeanServerPermission,"equals",EQUALS)=>Self::Compare(class==Class::MBeanServerPermission,true),
        (Class::MBeanServerPermission,"newPermissionCollection",COLLECTION)=>Self::Collection,
        (Class::MBeanServerPermissionCollection,"add",ADD)=>Self::Add,
        (Class::MBeanServerPermissionCollection,"implies",IMPLIES)=>Self::Contains,
        (Class::MBeanServerPermissionCollection,"elements",ENUMERATION)=>Self::Elements,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        k: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let string = l.runtime_string();
        let chars = l.classes.load("[C")?;
        match self {
            Self::Basic(server, actions) => {
                nonnull(1, l, c);
                if actions {
                    c.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(2),
                        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
                    ]);
                    invalid(l, c);
                    c.push(W::End);
                }
                if server {
                    let scratch = if actions { 3 } else { 2 };
                    c.push(W::I32Const(MBEAN_SERVER_PARSE));
                    for _ in 0..2 {
                        c.extend(standard::text(1, string, chars));
                    }
                    c.extend([
                        W::I32Const(0),
                        W::Call(l.import(Import::JmxPermission)),
                        W::LocalSet(scratch),
                        cast(chars),
                        W::StructNew(string),
                        W::LocalSet(1),
                        W::LocalGet(scratch),
                        W::I32Eqz,
                    ]);
                    invalid(l, c);
                    store(k, SERVER_MASK, 0, W::LocalGet(scratch), c);
                } else {
                    for name in ["register", "*"] {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(concat::word(name, l)),
                            W::Call(l.string_equals()),
                        ]);
                    }
                    c.extend([W::I32Or, W::I32Eqz]);
                    invalid(l, c);
                }
                return initialize_basic(k, actions, l, c);
            }
            Self::Init(parts) => {
                if parts {
                    for i in 1..=3 {
                        if i == 2 {
                            c.push(W::Call(concat::word("#", l)));
                        }
                        if i == 3 {
                            c.push(W::Call(concat::word("[", l)));
                        }
                        c.extend([
                            W::LocalGet(i),
                            W::RefIsNull,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::Call(concat::word("-", l)),
                            W::Else,
                            W::LocalGet(i),
                        ]);
                        if i == 3 {
                            c.push(W::Call(virtual_call(
                                Builtin::by_name("javax/management/ObjectName").unwrap(),
                                "getCanonicalName",
                                TEXT,
                                l,
                            )?));
                        }
                        c.push(W::End);
                    }
                    c.extend([
                        W::Call(concat::word("]", l)),
                        W::Call(l.concatenate_strings(6)),
                        W::LocalSet(1),
                        W::LocalGet(4),
                        W::LocalSet(2),
                    ]);
                }
                let scratch = if parts { 5 } else { 3 };
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                ]);
                invalid(l, c);
                c.push(W::I32Const(MBEAN_PARSE));
                for i in [1, 2] {
                    c.extend(standard::text(i, string, chars));
                }
                c.extend([
                    W::I32Const(0),
                    W::Call(l.import(Import::JmxPermission)),
                    W::LocalSet(scratch),
                    W::Drop,
                    W::LocalGet(scratch),
                    W::I32Eqz,
                ]);
                invalid(l, c);
                store(k, NAME, 0, W::LocalGet(1), c);
                store(k, ACTIONS, 0, W::LocalGet(2), c);
                store(k, MASK, 0, W::LocalGet(scratch), c);
                return Ok(vec![ValType::I32]);
            }
            Self::Actions => field(k, ACTIONS, 0, c),
            Self::Hash(true) => field(k, SERVER_MASK, 0, c),
            Self::Hash(false) => {
                let hash = virtual_call(Builtin::String, "hashCode", "()I", l)?;
                for slot in [NAME, ACTIONS] {
                    field(k, slot, 0, c);
                    c.push(W::Call(hash));
                }
                c.push(W::I32Add);
            }
            Self::Compare(server, equals) => {
                c.push(W::LocalGet(1));
                l.type_test(k, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                let mask = if server { SERVER_MASK } else { MASK };
                field(k, mask, 0, c);
                if !equals {
                    if !server {
                        // queryMBeans implies queryNames only for implication,
                        // not for equality or the original actions string.
                        c.extend([W::I32Const(QUERY_NAMES), W::I32Const(0)]);
                        field(k, mask, 0, c);
                        c.extend([
                            W::I32Const(QUERY_MBEANS),
                            W::I32And,
                            W::Select,
                            W::I32Or,
                        ]);
                    }
                    field(k, mask, 1, c);
                    c.push(W::I32And);
                }
                field(k, mask, 1, c);
                c.push(W::I32Eq);
                if !server {
                    c.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                    if equals {
                        for i in [0, 1] {
                            field(k, NAME, i, c);
                        }
                        c.push(W::Call(l.string_equals()));
                    } else {
                        c.push(W::I32Const(MBEAN_MATCH));
                        for i in [0, 1] {
                            field(k, NAME, i, c);
                            c.extend(standard::backing(string, chars));
                        }
                        c.extend([
                            W::I32Const(0),
                            W::Call(l.import(Import::JmxPermission)),
                            W::Return,
                        ]);
                    }
                }
            }
            Self::Collection => c.push(W::StructNewDefault(
                l.builtin_instance(Class::MBeanServerPermissionCollection.builtin()),
            )),
            Self::Contains => {
                field(k, MEMBER, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                field(k, MEMBER, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(PERMISSION, "implies", IMPLIES, l)?),
                    W::End,
                ]);
            }
            Self::Add => {
                let server = Class::MBeanServerPermission.builtin();
                let (kind, init) = collections::constructor(k, server, STRING, l)?;
                c.push(W::LocalGet(1));
                l.type_test(kind, c);
                c.push(W::I32Eqz);
                invalid(l, c);
                field(k, 0, 0, c);
                c.push(W::If(BlockType::Empty));
                error(
                    Builtin::SecurityException,
                    "read-only permission collection",
                    l,
                    c,
                );
                c.push(W::End);
                field(k, MEMBER, 0, c);
                c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                store(k, MEMBER, 0, W::LocalGet(1), c);
                c.extend([
                    W::Return,
                    W::End,
                    W::StructNewDefault(kind),
                    W::LocalTee(3),
                    W::I32Const(MBEAN_SERVER_UNION),
                ]);
                for i in [1, 2] {
                    field(kind, NAME, i, c);
                    c.extend(standard::backing(string, chars));
                }
                for i in [1, 2] {
                    field(kind, SERVER_MASK, i, c);
                }
                c.extend([
                    W::I32Or,
                    W::Call(l.import(Import::JmxPermission)),
                    W::Drop,
                    cast(chars),
                    W::StructNew(string),
                    W::Call(init),
                ]);
                store(k, MEMBER, 0, W::LocalGet(3), c);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Elements => {
                let util = Builtin::Collections(collections::Class::Collections);
                field(k, MEMBER, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(static_call(k, util, "emptyEnumeration", ENUMERATION, l)?),
                    W::Else,
                ]);
                field(k, MEMBER, 0, c);
                c.extend([
                    W::Call(static_call(
                        k,
                        util,
                        "singletonList",
                        "(Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?),
                    W::Call(static_call(
                        k,
                        util,
                        "enumeration",
                        "(Ljava/util/Collection;)Ljava/util/Enumeration;",
                        l,
                    )?),
                    W::End,
                ]);
            }
        }
        Ok(vec![])
    }
}
fn invalid<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    error(
        Builtin::IllegalArgumentException,
        "invalid JMX permission",
        l,
        c,
    );
    c.push(W::End);
}

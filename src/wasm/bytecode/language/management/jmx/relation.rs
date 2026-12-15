//! Relation role values, cardinality metadata and checked exceptions.
mod info;
mod lists;
pub(in crate::wasm::bytecode) mod notification;
mod service;
mod support;
use super::{Class as Jmx, builtin as jmx};
pub(super) mod types;
use crate::{
    java::classfile::{ABSTRACT, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{
        collections,
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const ARRAY_LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const STR: &str = "()Ljava/lang/String;";
const ITEM: &str = "()Ljava/lang/Object;";
const SET_NAME: &str = "(Ljava/lang/String;)V";
const SET_LIST: &str = "(Ljava/util/List;)V";
const ROLE_INIT: &str = "(Ljava/lang/String;Ljava/util/List;)V";
const UNRESOLVED_INIT: &str = "(Ljava/lang/String;Ljava/util/List;I)V";
const NOTICE: &str = "(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/ObjectName;Ljava/util/List;)V";
const UPDATE: &str = "(Ljava/lang/String;Ljava/lang/Object;JJLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/ObjectName;Ljava/lang/String;Ljava/util/List;Ljava/util/List;)V";
const INVALID: &str = "Invalid parameter.";
macro_rules! classes {
 ($($kind:ident),+) => {
 #[derive(Clone,Copy,Eq,PartialEq)]
 pub(in crate::wasm::bytecode) enum Class { $($kind),+ }
 impl Class {
 pub(in crate::wasm::bytecode) const ALL:&'static [Self]=&[$($kind),+];
 pub(in crate::wasm::bytecode) fn name(self)->&'static str { match self {$($kind=>concat!("javax/management/relation/",stringify!($kind))),+} }
 }
 }
}
classes!(
    Relation,
    RelationSupport,
    RelationSupportMBean,
    RelationNotification,
    RelationService,
    RelationServiceMBean,
    RelationType,
    RelationTypeSupport,
    RoleList,
    RoleUnresolvedList,
    RoleResult,
    Role,
    RoleUnresolved,
    RoleStatus,
    RoleInfo,
    RelationException,
    InvalidRelationIdException,
    InvalidRelationServiceException,
    InvalidRelationTypeException,
    InvalidRoleInfoException,
    InvalidRoleValueException,
    RelationNotFoundException,
    RelationServiceNotRegisteredException,
    RelationTypeNotFoundException,
    RoleInfoNotFoundException,
    RoleNotFoundException
);
use Class::*;
const fn builtin(k: Class) -> Builtin {
    super::builtin(super::Class::Relation(k))
}
impl Class {
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        if matches!(
            self,
            RelationType | RelationServiceMBean | Relation | RelationSupportMBean
        ) {
            PUBLIC | ABSTRACT | INTERFACE
        } else {
            PUBLIC
        }
    }
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            RoleList | RoleUnresolvedList => ARRAY_LIST,
            RelationType | RelationTypeSupport | Role | RoleUnresolved | RoleInfo | RoleStatus
            | RoleResult => Builtin::Object,
            RelationNotification => jmx(Jmx::Notification),
            RelationService => jmx(Jmx::NotificationSupport),
            RelationServiceMBean | Relation | RelationSupport | RelationSupportMBean => {
                Builtin::Object
            }
            RelationException => super::builtin(super::Class::Exception),
            _ => builtin(RelationException),
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> &'static [Builtin] {
        match self {
            RelationSupport => const { &[builtin(RelationSupportMBean), jmx(Jmx::Registration)] },
            RelationSupportMBean => const { &[builtin(Relation)] },
            RelationService => {
                const {
                    &[
                        builtin(RelationServiceMBean),
                        jmx(Jmx::Registration),
                        jmx(Jmx::NotificationListener),
                    ]
                }
            }
            RelationTypeSupport => const { &[builtin(RelationType)] },
            RelationType | Role | RoleUnresolved | RoleInfo | RoleResult => {
                &[Builtin::Serializable]
            }
            _ => &[],
        }
    }
    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        match self {
            RelationSupport => &[
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD,
            ],
            RelationNotification => &[PAYLOAD; 7],
            RelationService => &[
                INT,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I64,
                PAYLOAD,
                PAYLOAD,
                INT,
                PAYLOAD,
            ],
            RoleList | RoleUnresolvedList => &[INT, INT],
            Role | RoleResult => &[PAYLOAD, PAYLOAD],
            RelationTypeSupport | RoleUnresolved => &[PAYLOAD, PAYLOAD, INT],
            RoleInfo => &[PAYLOAD, PAYLOAD, INT, INT, INT, INT, PAYLOAD],
            _ => &[],
        }
    }
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Exception(bool),
    Empty,
    Status,
    Get(u32),
    Name,
    Value(bool),
    Problem,
    Init(bool),
    Clone(bool),
    Text(Class),
    Join,
    Info(u32),
    Degree(bool),
    List(lists::Op),
    Type(types::Op),
    Service(service::Op),
    Support(support::Op),
    Notify(bool),
    Snapshot(u32),
}
impl Method {
    runtime_methods! {
     class,name,descriptor=>Self;
     (RelationNotification,"<init>",NOTICE|UPDATE)=>Self::Notify(descriptor==UPDATE),
     (RelationNotification,"getRelationId",STR)=>Self::Get(7),
     (RelationNotification,"getRelationTypeName",STR)=>Self::Get(8),
     (RelationNotification,"getObjectName","()Ljavax/management/ObjectName;")=>Self::Get(9),
     (RelationNotification,"getRoleName",STR)=>Self::Get(10),
     (RelationNotification,"getMBeansToUnregister","()Ljava/util/List;")=>Self::Snapshot(11),
     (RelationNotification,"getNewRoleValue","()Ljava/util/List;")=>Self::Snapshot(12),
     (RelationNotification,"getOldRoleValue","()Ljava/util/List;")=>Self::Snapshot(13),
     (RelationException|InvalidRelationIdException|InvalidRelationServiceException|InvalidRelationTypeException|InvalidRoleInfoException|InvalidRoleValueException|RelationNotFoundException|RelationServiceNotRegisteredException|RelationTypeNotFoundException|RoleInfoNotFoundException|RoleNotFoundException,"<init>","()V"|SET_NAME)=>Self::Exception(descriptor==SET_NAME),
     (RoleStatus,"<init>","()V")=>Self::Empty,
     (RoleStatus,"isRoleStatus","(I)Z")=>Self::Status,
     (Role,"<init>",ROLE_INIT)=>Self::Init(false),
     (RoleUnresolved,"<init>",UNRESOLVED_INIT)=>Self::Init(true),
     (Role|RoleUnresolved,"getRoleName",STR)=>Self::Get(0),
     (Role|RoleUnresolved,"getRoleValue","()Ljava/util/List;")=>Self::Get(1),
     (Role|RoleUnresolved,"setRoleName",SET_NAME)=>Self::Name,
     (Role|RoleUnresolved,"setRoleValue",SET_LIST)=>Self::Value(class==RoleUnresolved),
     (Role|RoleUnresolved,"clone",ITEM)=>Self::Clone(class==RoleUnresolved),
     (Role|RoleUnresolved|RoleInfo,"toString",STR)=>Self::Text(class),
     (Role,"roleValueToString","(Ljava/util/List;)Ljava/lang/String;")=>Self::Join,
     (RoleUnresolved,"getProblemType","()I")=>Self::Get(2),
     (RoleUnresolved,"setProblemType","(I)V")=>Self::Problem,
     (RoleInfo,"<init>","(Ljava/lang/String;Ljava/lang/String;ZZIILjava/lang/String;)V")=>Self::Info(7),
     (RoleInfo,"<init>","(Ljava/lang/String;Ljava/lang/String;ZZ)V")=>Self::Info(4),
     (RoleInfo,"<init>","(Ljava/lang/String;Ljava/lang/String;)V")=>Self::Info(2),
     (RoleInfo,"<init>","(Ljavax/management/relation/RoleInfo;)V")=>Self::Info(1),
     (RoleInfo,"getName",STR)=>Self::Get(0),
     (RoleInfo,"getRefMBeanClassName",STR)=>Self::Get(1),
     (RoleInfo,"isReadable","()Z")=>Self::Get(2),
     (RoleInfo,"isWritable","()Z")=>Self::Get(3),
     (RoleInfo,"getMinDegree","()I")=>Self::Get(4),
     (RoleInfo,"getMaxDegree","()I")=>Self::Get(5),
     (RoleInfo,"getDescription",STR)=>Self::Get(6),
     (RoleInfo,"checkMinDegree"|"checkMaxDegree","(I)Z")=>Self::Degree(name=="checkMinDegree"),
    }
    pub(in crate::wasm::bytecode) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Self::operation(k, n, d)
            .or_else(|| {
                support::Op::operation(k, n, d).map(|op| {
                    Self::Support(if k.flags() & INTERFACE != 0 {
                        support::Op::Abstract
                    } else {
                        op
                    })
                })
            })
            .or_else(|| lists::Op::operation(k, n, d).map(Self::List))
            .or_else(|| types::Op::operation(k, n, d).map(Self::Type))
            .or_else(|| {
                service::Op::operation(k, n, d).map(|op| {
                    Self::Service(if k == RelationServiceMBean {
                        service::Op::Abstract
                    } else {
                        op
                    })
                })
            })
    }
    pub(in crate::wasm::bytecode) fn signatures(
        k: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(k)
            .chain(lists::Op::operation_signatures(k))
            .chain(types::Op::operation_signatures(k))
            .chain(service::Op::operation_signatures(k))
            .chain(support::Op::operation_signatures(k))
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        match self {
            Self::Type(op) => op.flags(),
            Self::Support(support::Op::Abstract) | Self::Service(service::Op::Abstract) => {
                PUBLIC | ABSTRACT
            }
            Self::Status | Self::Join => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Support(op) => return op.emit(class, l, c),
            Self::Service(op) => return op.emit(class, l, c),
            Self::Notify(update) => return notification::init(update, class, l, c),
            Self::Snapshot(slot) => return notification::snapshot(slot, class, l, c),
            Self::Type(op) => return op.emit(class, l, c),
            Self::List(op) => return op.emit(class, l, c),
            Self::Empty => {}
            Self::Exception(message) => {
                let parent = l
                    .classes
                    .parent(class)
                    .context("relation exception parent")?;
                let reference = MethodRef {
                    class: l.classes.name(parent).into(),
                    name: "<init>".into(),
                    descriptor: if message { SET_NAME } else { "()V" }.into(),
                };
                let init = l
                    .construct(class, &reference, parent, class)?
                    .context("relation exception constructor")?;
                c.push(W::LocalGet(0));
                if message {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(init));
            }
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Status => status(0, c),
            Self::Name => {
                required(1, INVALID, l, c);
                store(class, 0, 1, c);
            }
            Self::Problem => problem(class, 1, l, c),
            Self::Value(nullable) => {
                if !nullable {
                    required(1, INVALID, l, c);
                }
                return value(class, 1, 2, nullable, l, c);
            }
            Self::Init(unresolved) => {
                let msg = if unresolved {
                    INVALID
                } else {
                    "Invalid parameter"
                };
                required(1, msg, l, c);
                if !unresolved {
                    required(2, msg, l, c);
                }
                store(class, 0, 1, c);
                let locals = value(class, 2, if unresolved { 4 } else { 3 }, unresolved, l, c)?;
                if unresolved {
                    problem(class, 3, l, c);
                }
                return Ok(locals);
            }
            Self::Clone(unresolved) => {
                let (ty, init) = if unresolved {
                    collections::constructor(class, builtin(RoleUnresolved), UNRESOLVED_INIT, l)?
                } else {
                    collections::constructor(class, builtin(Role), ROLE_INIT, l)?
                };
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                for index in 0..if unresolved { 3 } else { 2 } {
                    field(class, index, 0, c);
                }
                c.extend([W::Call(init), W::LocalGet(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Info(n) => return info::init(n, class, l, c),
            Self::Degree(min) => info::check(min, class, c),
            Self::Text(RoleInfo) => info::text(class, l, c)?,
            Self::Join | Self::Text(_) => return text(self, class, l, c),
        }
        Ok(vec![])
    }
}
fn store(class: u32, slot: u32, arg: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(arg),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ])
}
fn required<R: Read + Seek>(arg: u32, msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(arg), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}
fn status(arg: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(arg),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(7),
        W::I32LtU,
    ]);
}
fn problem<R: Read + Seek>(class: u32, arg: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    status(arg, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word("Incorrect problem type.", l)),
        c,
    );
    c.push(W::End);
    store(class, 2, arg, c);
}
fn value<R: Read + Seek>(
    class: u32,
    arg: u32,
    temp: u32,
    nullable: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, init) = collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
    if nullable {
        c.extend([
            W::LocalGet(arg),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(temp),
        W::LocalGet(arg),
        W::Call(init),
    ]);
    if nullable {
        c.push(W::End);
    }
    store(class, 1, temp, c);
    Ok(vec![PAYLOAD])
}

fn text<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const VALUES: u32 = 2;
    const CURSOR: u32 = 3;
    const ITEM_VALUE: u32 = 4;
    let join = matches!(method, Method::Join);
    let unresolved = matches!(method, Method::Text(RoleUnresolved));
    let iterator = Builtin::Collections(collections::Class::Iterator);
    let builder = Builtin::StringBuilder;
    let (ty, init) = collections::constructor(class, builder, "()V", l)?;
    let append = virtual_call(
        builder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(OUT), W::Call(init)]);
    if join {
        required(0, "Invalid parameter", l, c);
        c.extend([W::LocalGet(0), W::LocalSet(VALUES)]);
    } else {
        c.extend([
            W::LocalGet(OUT),
            W::Call(word("role name: ", l)),
            W::Call(append),
        ]);
        field(class, 0, 0, c);
        c.extend([W::Call(append), W::Drop]);
        field(class, 1, 0, c);
        c.extend([
            W::LocalTee(VALUES),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(OUT),
            W::Call(word(
                if unresolved {
                    "; value: "
                } else {
                    "; role value: "
                },
                l,
            )),
            W::Call(append),
            W::Drop,
        ]);
    }
    let has = virtual_call(iterator, "hasNext", "()Z", l)?;
    c.extend([
        W::LocalGet(VALUES),
        W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(iterator, "next", ITEM, l)?),
        W::LocalSet(ITEM_VALUE),
    ]);
    nonnull(ITEM_VALUE, l, c);
    c.extend([
        W::LocalGet(OUT),
        W::LocalGet(ITEM_VALUE),
        W::Call(l.object_to_string()?),
        W::Call(append),
        W::Drop,
        W::LocalGet(CURSOR),
        W::Call(has),
        W::If(BlockType::Empty),
        W::LocalGet(OUT),
        W::Call(word(if join { "\n" } else { ", " }, l)),
        W::Call(append),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !join {
        c.push(W::End);
    }
    if unresolved {
        c.extend([
            W::LocalGet(OUT),
            W::Call(word("; problem type: ", l)),
            W::Call(append),
        ]);
        field(class, 2, 0, c);
        c.extend([
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::Call(append),
            W::Drop,
        ]);
    }
    c.extend([
        W::LocalGet(OUT),
        W::Call(virtual_call(builder, "toString", STR, l)?),
    ]);
    Ok(vec![PAYLOAD; 4])
}

fn parent_init<R: Read + Seek>(class: u32, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    let parent = l.classes.parent(class).context("relation parent")?;
    let reference = MethodRef {
        class: l.classes.name(parent).into(),
        name: "<init>".into(),
        descriptor: desc.into(),
    };
    l.construct(class, &reference, parent, class)?
        .context("relation parent constructor")
}

// A single-role operation translates RoleStatus into the corresponding
// checked exception. Batch operations preserve the status in RoleUnresolved.
fn role_error<R: Read + Seek>(
    code: u32,
    key: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    for (status, reason) in [
        (1, " does not exist in relation."),
        (2, " is not readable."),
        (3, " is not writable."),
        (
            4,
            " has a number of MBean references less than the expected minimum degree.",
        ),
        (
            5,
            " has a number of MBean references greater than the expected maximum degree.",
        ),
        (
            6,
            " has an MBean reference to an MBean not of the expected class of references for that role.",
        ),
        (7, " has a reference to null or to an MBean not registered."),
    ] {
        c.extend([
            W::LocalGet(code),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(key),
            W::Call(word(reason, l)),
            W::Call(l.concatenate_strings(2)),
            W::LocalSet(temp),
        ]);
        exceptions::throw_new_with_message(
            l.exception(builtin(if status <= 3 {
                RoleNotFoundException
            } else {
                InvalidRoleValueException
            })),
            W::LocalGet(temp),
            c,
        );
        c.push(W::End);
    }
}

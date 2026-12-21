//! Disconnected row-set metadata, warning chains, events and JDBC type codes.
mod api;
mod column;
pub(super) use api::JDBC_TYPES;

use super::{
    Body, beans,
    boxing::Primitive,
    collections, concat,
    documents::{cast, field, nonnull, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    sql,
};
use crate::java::classfile::{ENUM, FINAL, MethodRef, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const I: ValType = ValType::I32;
const R: ValType = PAYLOAD;
const STRING: &str = "Ljava/lang/String;";
const JDBC: Builtin = Builtin::RowMeta(JdbcType);
const SQL: Builtin = Builtin::Sql(sql::Class::Exception);
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
use crate::wasm::bytecode::NIL;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Metadata,
    Column,
    Event,
    Warning,
    Types,
    JdbcType,
    RowIdLifetime,
    ClientInfoStatus,
    PseudoColumnUsage,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Metadata,
        Column,
        Event,
        Warning,
        Types,
        JdbcType,
        RowIdLifetime,
        ClientInfoStatus,
        PseudoColumnUsage,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Metadata => "javax/sql/rowset/RowSetMetaDataImpl",
            Column => "javawc/internal/RowMetadataColumn",
            Event => "javax/sql/RowSetEvent",
            Warning => "javax/sql/rowset/RowSetWarning",
            Types => "java/sql/Types",
            JdbcType => "java/sql/JDBCType",
            RowIdLifetime => "java/sql/RowIdLifetime",
            ClientInfoStatus => "java/sql/ClientInfoStatus",
            PseudoColumnUsage => "java/sql/PseudoColumnUsage",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Column => FINAL,
            JdbcType | RowIdLifetime | ClientInfoStatus | PseudoColumnUsage => {
                PUBLIC | ENUM | FINAL
            }
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            JdbcType | RowIdLifetime | ClientInfoStatus | PseudoColumnUsage => Builtin::Enum,
            Warning => SQL,
            Event => Builtin::Beans(beans::Class::EventObject),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Metadata => vec![
                Builtin::by_name("javax/sql/RowSetMetaData").expect("JDBC metadata contract"),
                Builtin::Serializable,
            ],
            JdbcType => vec![Builtin::by_name("java/sql/SQLType").expect("JDBC SQLType")],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Metadata => &[I, R],
            Column => column::FIELDS,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(class).iter().copied()
    }
    pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Self> {
        Self::signatures(class)
            .find(|&(n, d)| (n, d) == (name, desc))
            .map(|(n, d)| Self(class, n, d))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self.1, "valueOf" | "values") {
                STATIC
            } else {
                0
            }
    }
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<Rd>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, name, desc) = self;
        let mut locals = vec![];
        match (owner, name) {
            (Warning | Event, "<init>") => {
                let parent = owner.parent();
                let signature = if owner == Event {
                    "(Ljava/lang/Object;)V"
                } else {
                    desc
                };
                let ancestor = l.classes.load_builtin(parent);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: parent.name().into(),
                            name: "<init>".into(),
                            descriptor: signature.into(),
                        },
                        ancestor,
                        class,
                    )?
                    .expect("JDBC parent constructor");
                c.push(W::LocalGet(0));
                for arg in 1..=(signature.matches(';').count() as u32
                    + u32::from(signature.ends_with("I)V")))
                {
                    c.push(W::LocalGet(arg))
                }
                c.push(W::Call(init))
            }
            (Warning, "setNextWarning") => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    SQL,
                    "setNextException",
                    "(Ljava/sql/SQLException;)V",
                    l,
                )?),
            ]),
            (Warning, "getNextWarning") => {
                locals.push(R);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        SQL,
                        "getNextException",
                        "()Ljava/sql/SQLException;",
                        l,
                    )?),
                    W::LocalTee(1),
                    W::RefTestNullable(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Error),
                    lit(
                        "RowSetWarning chain holds value that is not a RowSetWarning: ",
                        l,
                    ),
                    c,
                );
                c.extend([W::End, W::LocalGet(1)])
            }
            (RowIdLifetime | ClientInfoStatus | PseudoColumnUsage, "values") => {
                enums::values(Builtin::RowMeta(owner), l, c)?
            }
            (RowIdLifetime | ClientInfoStatus | PseudoColumnUsage, "valueOf") => {
                enums::value_of(Builtin::RowMeta(owner), l, c)
            }
            (JdbcType, "values") => enums::values(JDBC, l, c)?,
            (JdbcType, "valueOf") if desc.starts_with("(Ljava") => enums::value_of(JDBC, l, c),
            (JdbcType, "valueOf") => {
                c.push(W::Call(l.initialize(class)));
                for (i, &v) in api::VALUES.iter().enumerate() {
                    c.extend([
                        W::LocalGet(0),
                        W::I32Const(v),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::GlobalGet(l.object_constant(JDBC, JDBC_TYPES[i]).index),
                        W::Return,
                        W::End,
                    ])
                }
                locals.push(R);
                c.extend([
                    lit("Type:", l),
                    W::LocalGet(0),
                    int_text(class, l)?,
                    lit(" is not a valid Types.java value.", l),
                    W::Call(l.concatenate_strings(3)),
                    W::LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(1),
                    c,
                )
            }
            (JdbcType, "getName") => field(class, 0, 0, c),
            (JdbcType, "getVendor") => c.push(lit("java.sql", l)),
            (JdbcType, "getVendorTypeNumber") => {
                c.push(W::Block(BlockType::Result(I)));
                for (i, &v) in api::VALUES.iter().enumerate() {
                    c.push(W::I32Const(v));
                    field(class, 1, 0, c);
                    c.extend([W::I32Const(i as i32), W::I32Eq, W::BrIf(0), W::Drop])
                }
                c.extend([W::Unreachable, W::End, boxed(class, l)?]);
            }
            (Metadata, _) => locals = column::emit(self, class, l, c)?,
            _ => unreachable!(),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn lit<Rd: Read + Seek>(s: &str, l: &mut Linker<Rd>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn int_text<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        INTEGER,
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?))
}
fn boxed<Rd: Read + Seek>(class: u32, l: &mut Linker<Rd>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        INTEGER,
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )?))
}

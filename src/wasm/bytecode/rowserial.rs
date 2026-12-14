//! Detached JDBC values and SQLData attribute streams backed by WasmGC arrays.
mod api;
mod lob;
mod stream;
mod values;
use super::{
    Body,
    boxing::Primitive,
    collections, crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    sql, streams,
};
use crate::java::classfile::{MethodRef, PUBLIC};
use Class::*;
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const SQL: Builtin = Builtin::Sql(sql::Class::Exception);
const ERROR: Builtin = Builtin::RowSerial(SerialException);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
const OBJECTS: &str = "[Ljava/lang/Object;";
fn jdbc(name: &str) -> Builtin {
    Builtin::by_name(name).expect("JDBC contract")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    SQLInputImpl,
    SerialClob,
    SerialJavaObject,
    SerialException,
    SerialBlob,
    SerialStruct,
    SerialRef,
    SerialDatalink,
    SerialArray,
    SQLOutputImpl,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        SQLInputImpl,
        SerialClob,
        SerialJavaObject,
        SerialException,
        SerialBlob,
        SerialStruct,
        SerialRef,
        SerialDatalink,
        SerialArray,
        SQLOutputImpl,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            SQLInputImpl => "javax/sql/rowset/serial/SQLInputImpl",
            SerialClob => "javax/sql/rowset/serial/SerialClob",
            SerialJavaObject => "javax/sql/rowset/serial/SerialJavaObject",
            SerialException => "javax/sql/rowset/serial/SerialException",
            SerialBlob => "javax/sql/rowset/serial/SerialBlob",
            SerialStruct => "javax/sql/rowset/serial/SerialStruct",
            SerialRef => "javax/sql/rowset/serial/SerialRef",
            SerialDatalink => "javax/sql/rowset/serial/SerialDatalink",
            SerialArray => "javax/sql/rowset/serial/SerialArray",
            SQLOutputImpl => "javax/sql/rowset/serial/SQLOutputImpl",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
    }
    pub(super) fn parent(self) -> Builtin {
        if self == SerialException {
            SQL
        } else {
            Builtin::Object
        }
    }
    pub(super) fn contract(self) -> Option<Builtin> {
        Some(jdbc(match self {
            SerialArray => "java/sql/Array",
            SerialBlob => "java/sql/Blob",
            SerialClob => "java/sql/Clob",
            SerialRef => "java/sql/Ref",
            SerialStruct => "java/sql/Struct",
            SQLInputImpl => "java/sql/SQLInput",
            SQLOutputImpl => "java/sql/SQLOutput",
            _ => return None,
        }))
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        let mut list: Vec<_> = self.contract().into_iter().collect();
        if !matches!(self, SerialException | SQLInputImpl | SQLOutputImpl) {
            list.extend([Builtin::Serializable, Builtin::Cloneable])
        }
        list
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            SerialException => &[],
            SerialBlob | SerialClob | SerialArray | SQLInputImpl => &[PAYLOAD, PAYLOAD, INT, INT],
            SerialStruct | SQLOutputImpl => &[PAYLOAD, PAYLOAD],
            SerialDatalink | SerialJavaObject => &[PAYLOAD],
            SerialRef => &[PAYLOAD; 3],
        }
    }
}
pub(crate) fn method_exceptions(owner: &str, name: &str, desc: &str) -> &'static [&'static str] {
    Class::ALL
        .iter()
        .find(|x| x.name() == owner)
        .and_then(|&x| {
            api::entries(x)
                .iter()
                .find(|(n, d, _)| *n == name && *d == desc)
        })
        .map_or(&[], |row| row.2)
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(a, b)| (n, d) == (a, b))
            .map(|(name, desc)| Self { owner, name, desc })
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = match (self.owner, self.name) {
            (SerialException, _) => {
                if self.desc != "()V" {
                    set(class, super::exceptions::DETAIL_FIELD, 1, c)
                }
                vec![]
            }
            (SQLInputImpl | SQLOutputImpl, _) => stream::emit(self, class, l, c)?,
            (_, "equals" | "hashCode" | "clone") => values::common(self, class, l, c)?,
            (SerialBlob | SerialClob, _) => lob::emit(self, class, l, c)?,
            _ => values::emit(self, class, l, c)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn set(class: u32, index: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        store(class, index),
    ])
}
fn fail<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn require<R: Read + Seek>(local: u32, error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), W::RefIsNull]);
    fail(error, l, c)
}
fn init<R: Read + Seek>(kind: Builtin, desc: &str, l: &mut Linker<R>) -> Result<(u32, u32)> {
    let class = l.builtin_instance(kind);
    let method = MethodRef {
        class: kind.name().into(),
        name: "<init>".into(),
        descriptor: desc.into(),
    };
    Ok((
        class,
        l.construct(class, &method, class, class)?
            .context("JDBC constructor")?,
    ))
}
fn call<R: Read + Seek>(
    kind: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, name, desc, l)?))
}
fn copy(array: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_src: array,
        array_type_index_dst: array,
    }
}

//! Lookups and value semantics for java.net.http.HttpHeaders.

pub(super) mod factory;
mod map;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{collections::empty::empty_list, exceptions::Builtin, link::Linker, streams},
    },
};

use super::{
    Class,
    Class::*,
    emit::{cast, empty_array, get, instance, nonnull, string_chars},
    upload::virtual_call,
};

/// Wrap immutable name/value pairs, sharing the empty headers instance
/// between HttpHeaders.of and request snapshots.
pub(super) fn wrap_pairs<R: Read + Seek>(
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::{exceptions::PAYLOAD, link::NULL_REF};
    let headers = instance(Headers, linker);
    let pairs = linker.classes.load("[[C")?;
    let empty = linker.empty_http_headers();
    code.extend([
        W::LocalTee(scratch),
        cast(pairs),
        W::ArrayLen,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(scratch),
        W::RefNull(NULL_REF),
        W::StructNew(headers),
        W::Else,
        W::GlobalGet(empty),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::RefNull(NULL_REF),
        W::StructNew(headers),
        W::LocalTee(scratch),
        W::GlobalSet(empty),
    ]);
    linker.publish_shared_object(scratch, code);
    code.extend([W::End, W::GlobalGet(empty), W::End]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    First,
    FirstLong,
    All,
    Factory,
    Map,
    MapMethod(map::Method),
    Equals,
    Hash,
    Text,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| map::Method::operation(class, name, descriptor).map(Self::MapMethod))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(map::Method::operation_signatures(class))
    }

    runtime_methods! {
        class, name, descriptor => Self;
        (Headers, "firstValue", "(Ljava/lang/String;)Ljava/util/Optional;") => Self::First,
        (Headers, "firstValueAsLong", "(Ljava/lang/String;)Ljava/util/OptionalLong;") => Self::FirstLong,
        (Headers, "allValues", "(Ljava/lang/String;)Ljava/util/List;") => Self::All,
        (Headers, "of", "(Ljava/util/Map;Ljava/util/function/BiPredicate;)Ljava/net/http/HttpHeaders;") => Self::Factory,
        (Headers, "map", "()Ljava/util/Map;") => Self::Map,
        (Headers, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Headers, "hashCode", "()I") => Self::Hash,
        (Headers, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let pairs = linker.classes.load("[[C")?;
        let string = linker.runtime_string();
        let release = i32::from(linker.classes.target_release());
        match self {
            Self::Factory => return factory::emit(instance(Headers, linker), linker, code),
            Self::Map => return map::view(class, linker, code),
            Self::MapMethod(method) => return method.emit(class, linker, code),
            Self::All | Self::First => {
                // Preserve identity across name spellings and map lookups. The
                // cached map has no entries for fields with zero accepted values.
                nonnull(1, linker, code);
                let map = virtual_call(linker, Headers.name(), "map", "()Ljava/util/Map;", false)?;
                let get_values = virtual_call(
                    linker,
                    "java/util/Map",
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    true,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(map),
                    W::LocalGet(1),
                    W::Call(get_values),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                if matches!(self, Self::All) {
                    empty_list(false, linker, code);
                    code.extend([W::Return, W::End, W::LocalGet(1)]);
                } else {
                    let optional = instance(Optional, linker);
                    let first = virtual_call(
                        linker,
                        "java/util/List",
                        "get",
                        "(I)Ljava/lang/Object;",
                        true,
                    )?;
                    code.extend([
                        W::StructNewDefault(optional),
                        W::Return,
                        W::End,
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::Call(first),
                        W::StructNew(optional),
                    ]);
                }
            }
            Self::FirstLong => {
                // Parsing a primitive does not require materializing a map view.
                nonnull(1, linker, code);
                let optional =
                    linker.builtin_instance(Builtin::Streams(streams::Class::OptionalLong));
                let parse = linker.call(
                    class,
                    &MethodRef {
                        class: "java/lang/Long".into(),
                        name: "parseLong".into(),
                        descriptor: "(Ljava/lang/String;)J".into(),
                    },
                    false,
                )?;
                code.extend(get(class, 0, 0));
                code.push(cast(pairs));
                string_chars(1, linker, code)?;
                code.extend([
                    W::I32Const(release),
                    W::Call(linker.import(Import::HttpHeaderFirstValue)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(optional),
                    W::Return,
                    W::End,
                    W::I32Const(1),
                    W::LocalGet(1),
                    W::StructNew(string),
                    W::Call(parse),
                    W::StructNew(optional),
                ]);
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for local in 0..=1 {
                    code.extend(get(class, 0, local));
                    code.push(cast(pairs));
                }
                code.extend([
                    W::I32Const(release),
                    W::Call(linker.import(Import::HttpHeadersEqual)),
                ]);
            }
            Self::Hash | Self::Text => {
                code.extend(get(class, 0, 0));
                code.push(cast(pairs));
                if matches!(self, Self::Text) {
                    code.push(empty_array(linker.classes.load("[C")?));
                    code.extend([
                        W::I32Const(release),
                        W::Call(linker.import(Import::HttpHeadersText)),
                        W::StructNew(string),
                    ]);
                } else {
                    code.extend([
                        W::I32Const(release),
                        W::Call(linker.import(Import::HttpHeadersHash)),
                    ]);
                }
            }
        }
        Ok(Vec::new())
    }
}

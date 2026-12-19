//! Java-visible HttpCookie state and syntax operations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, cookie::*},
        bytecode::{
            arrays::ARRAY_HEAP,
            collections::{Class as Collection, snapshot_list},
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class,
    Class::HttpCookie,
    emit::{assign, cast, empty_array, get, nonnull},
};

const STRING: &str = "()Ljava/lang/String;";
const NEW_STRING: &str = "(Ljava/lang/String;)V";
const BOOLEAN: &str = "()Z";
const NEW_BOOLEAN: &str = "(Z)V";
pub(super) const STRUCT_HEAP: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Struct,
};

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I64,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Construct,
    Parse,
    Field(u32),
    Set(u32),
    IsSet(i32),
    SetFlag(i32),
    Domain,
    Version,
    DomainMatch,
    Hash,
    Equals,
    Expired,
    Text,
    Clone,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (HttpCookie, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Construct,
        (HttpCookie, "parse", "(Ljava/lang/String;)Ljava/util/List;") => Self::Parse,
        (HttpCookie, "getName", STRING) => Self::Field(NAME),
        (HttpCookie, "getValue", STRING) => Self::Field(VALUE),
        (HttpCookie, "setValue", NEW_STRING) => Self::Set(VALUE),
        (HttpCookie, "getComment", STRING) => Self::Field(COMMENT),
        (HttpCookie, "setComment", NEW_STRING) => Self::Set(COMMENT),
        (HttpCookie, "getCommentURL", STRING) => Self::Field(COMMENT_URL),
        (HttpCookie, "setCommentURL", NEW_STRING) => Self::Set(COMMENT_URL),
        (HttpCookie, "getDomain", STRING) => Self::Field(DOMAIN),
        (HttpCookie, "setDomain", NEW_STRING) => Self::Domain,
        (HttpCookie, "getPath", STRING) => Self::Field(PATH),
        (HttpCookie, "setPath", NEW_STRING) => Self::Set(PATH),
        (HttpCookie, "getPortlist", STRING) => Self::Field(PORTS),
        (HttpCookie, "setPortlist", NEW_STRING) => Self::Set(PORTS),
        (HttpCookie, "getMaxAge", "()J") => Self::Field(MAX_AGE),
        (HttpCookie, "setMaxAge", "(J)V") => Self::Set(MAX_AGE),
        (HttpCookie, "getVersion", "()I") => Self::Field(VERSION),
        (HttpCookie, "setVersion", "(I)V") => Self::Version,
        (HttpCookie, "getSecure", BOOLEAN) => Self::IsSet(SECURE),
        (HttpCookie, "setSecure", NEW_BOOLEAN) => Self::SetFlag(SECURE),
        (HttpCookie, "isHttpOnly", BOOLEAN) => Self::IsSet(HTTP_ONLY),
        (HttpCookie, "setHttpOnly", NEW_BOOLEAN) => Self::SetFlag(HTTP_ONLY),
        (HttpCookie, "getDiscard", BOOLEAN) => Self::IsSet(DISCARD),
        (HttpCookie, "setDiscard", NEW_BOOLEAN) => Self::SetFlag(DISCARD),
        (HttpCookie, "domainMatches", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::DomainMatch,
        (HttpCookie, "hasExpired", BOOLEAN) => Self::Expired,
        (HttpCookie, "hashCode", "()I") => Self::Hash,
        (HttpCookie, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (HttpCookie, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (HttpCookie, "toString", STRING) => Self::Text,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::Parse | Self::DomainMatch)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let empty = || W::RefNull(NULL_REF);
        let no_array = || W::RefNull(ARRAY_HEAP);
        let mut locals = Vec::new();
        match self {
            Self::Field(field) => code.extend(get(class, field, 0)),
            Self::Set(field) => assign(class, field, W::LocalGet(1), code),
            Self::Domain => {
                invoke(
                    LOWER_CASE,
                    W::LocalGet(1),
                    empty(),
                    no_array(),
                    linker,
                    code,
                );
                code.extend([W::LocalSet(1), W::Drop, W::Drop]);
                assign(class, DOMAIN, W::LocalGet(1), code);
            }
            Self::Version => {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                illegal("cookie version should be 0 or 1", linker, code);
                code.push(W::End);
                assign(class, VERSION, W::LocalGet(1), code);
            }
            Self::IsSet(mask) => {
                code.extend(get(class, FLAGS, 0));
                code.extend([W::I32Const(mask), W::I32And, W::I32Const(0), W::I32Ne]);
            }
            Self::SetFlag(mask) => {
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(class, FLAGS, 0));
                code.extend([
                    W::I32Const(!mask),
                    W::I32And,
                    W::I32Const(mask),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Select,
                    W::I32Or,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: FLAGS,
                    },
                ]);
            }
            Self::DomainMatch | Self::Hash | Self::Expired | Self::Equals => {
                let op = match self {
                    Self::DomainMatch => DOMAIN_MATCH,
                    Self::Equals => EQUAL,
                    Self::Hash => HASH,
                    _ => EXPIRED,
                };
                if matches!(self, Self::Equals) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                let second = if matches!(self, Self::DomainMatch | Self::Equals) {
                    W::LocalGet(1)
                } else {
                    empty()
                };
                invoke(op, W::LocalGet(0), second, no_array(), linker, code);
                code.extend([W::Drop, W::Drop]);
            }
            Self::Text => {
                let template = concat::word("", linker);
                invoke(
                    TEXT,
                    W::LocalGet(0),
                    W::Call(template),
                    no_array(),
                    linker,
                    code,
                );
                locals.push(PAYLOAD);
                code.extend([W::LocalSet(1), W::Drop, W::Drop, W::LocalGet(1)]);
            }
            Self::Clone => {
                for field in 0..FIELDS.len() as u32 {
                    code.extend(get(class, field, 0));
                }
                code.push(W::StructNew(class));
            }
            Self::Construct => {
                nonnull(1, linker, code);
                invoke(
                    NAME_CHECK,
                    W::LocalGet(1),
                    empty(),
                    no_array(),
                    linker,
                    code,
                );
                code.extend([W::LocalSet(1), W::Drop, W::If(BlockType::Empty)]);
                illegal("Illegal cookie name", linker, code);
                code.push(W::End);
                assign(class, NAME, W::LocalGet(1), code);
                assign(class, VALUE, W::LocalGet(2), code);
                assign(class, MAX_AGE, W::I64Const(-1), code);
                assign(class, VERSION, W::I32Const(1), code);
                let clock = linker.call(
                    class,
                    &MethodRef {
                        class: "java/lang/System".into(),
                        name: "currentTimeMillis".into(),
                        descriptor: "()J".into(),
                    },
                    false,
                )?;
                assign(class, CREATED, W::Call(clock), code);
            }
            Self::Parse => {
                nonnull(0, linker, code);
                let objects = linker.classes.load("[Ljava/lang/Object;")?;
                let witness = linker.builtin_instance(Builtin::Http(HttpCookie));
                invoke(
                    PARSE | (i32::from(linker.classes.target_release()) << PROFILE_SHIFT),
                    W::LocalGet(0),
                    W::StructNewDefault(witness),
                    empty_array(objects),
                    linker,
                    code,
                );
                locals.extend([PAYLOAD, ValType::I32]);
                code.extend([W::Drop, W::LocalSet(1), W::LocalSet(2)]);
                for (status, message) in [
                    (INVALID_NAME, "Illegal cookie name"),
                    (INVALID_PAIR, "Invalid cookie name-value pair"),
                    (EMPTY_HEADER, "Empty cookie header string"),
                    (INVALID_AGE, "Illegal cookie max-age attribute"),
                    (INVALID_VERSION, "cookie version should be 0 or 1"),
                ] {
                    code.extend([
                        W::LocalGet(2),
                        W::I32Const(status),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    illegal(message, linker, code);
                    code.push(W::End);
                }
                locals.push(PAYLOAD);
                mutable_list(1, 3, class, linker, code)?;
            }
        }
        Ok(locals)
    }
}

pub(super) fn mutable_list<R: Read + Seek>(
    array: u32,
    list: u32,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array_list = linker.builtin_instance(Builtin::Collections(Collection::ArrayList));
    let constructor = linker
        .construct(
            caller,
            &MethodRef {
                class: Collection::ArrayList.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/Collection;)V".into(),
            },
            array_list,
            array_list,
        )?
        .expect("ArrayList collection constructor");
    code.extend([W::StructNewDefault(array_list), W::LocalTee(list)]);
    snapshot_list(linker, code, |_, code| {
        code.push(W::LocalGet(array));
        Ok(())
    })?;
    code.extend([W::Call(constructor), W::LocalGet(list)]);
    Ok(())
}

fn invoke<R: Read + Seek>(
    op: i32,
    first: W<'static>,
    second: W<'static>,
    array: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(op),
        first,
        W::RefCastNullable(STRUCT_HEAP),
        second,
        W::RefCastNullable(STRUCT_HEAP),
        array,
        W::Call(linker.import(Import::HttpCookieOperation)),
    ]);
}

fn illegal<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(class, W::Call(concat::word(message, linker)), code);
}

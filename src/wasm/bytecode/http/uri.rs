//! URI text shared by network clients and file-system providers.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, uri as part},
        bytecode::{
            arrays::ARRAY_HEAP,
            concat,
            documents::{field, nonnull, virtual_call},
            exceptions::{self, Builtin, DETAIL_FIELD, PAYLOAD, TAG, THROWABLE_FIELDS},
            link::{Linker, NULL_REF},
            standard,
        },
    },
};

use super::{
    Class,
    Class::{Uri, UriSyntax},
};

const STRING: &str = "()Ljava/lang/String;";
const URI: &str = "()Ljava/net/URI;";
const WITH_URI: &str = "(Ljava/net/URI;)Ljava/net/URI;";
const WITH_STRING: &str = "(Ljava/lang/String;)Ljava/net/URI;";
const INPUT: u32 = THROWABLE_FIELDS.len() as u32;
const INDEX: u32 = INPUT + 1;
const CHECKED: Builtin = Builtin::Http(UriSyntax);
const INIT: &str = "(Ljava/lang/String;Ljava/lang/String;I)V";
const AUTHORITY_INIT: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const SERVER_INIT: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const SPECIFIC_INIT: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const HOST_INIT: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";

pub(in crate::wasm::bytecode) fn from_text<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let uri = linker.builtin_instance(Builtin::Http(Uri));
    code.extend([W::RefNull(NULL_REF), W::StructNew(uri)]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Construct,
    ConstructAuthority,
    ParseServer,
    ConstructServer,
    ConstructSpecific,
    ConstructHost,
    Part(i32, bool),
    Port,
    Absolute,
    Opaque,
    Normalize,
    Resolve(bool),
    Relativize,
    Compare(bool),
    Equals,
    Hash,
    ToUrl,
    SyntaxConstructor(bool),
    SyntaxField(u32),
    SyntaxMessage,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Uri, "<init>", "(Ljava/lang/String;)V") => Self::Construct,
        (Uri, "<init>", AUTHORITY_INIT) => Self::ConstructAuthority,
        (Uri, "parseServerAuthority", URI) => Self::ParseServer,
        (Uri, "<init>", SERVER_INIT) => Self::ConstructServer,
        (Uri, "<init>", SPECIFIC_INIT) => Self::ConstructSpecific,
        (Uri, "<init>", HOST_INIT) => Self::ConstructHost,
        (Uri, "create", "(Ljava/lang/String;)Ljava/net/URI;") => Self::Create,
        (Uri, "toASCIIString", STRING) => Self::Part(part::ASCII, false),
        (Uri, "getScheme", STRING) => Self::Part(part::SCHEME, false),
        (Uri, "getRawSchemeSpecificPart", STRING) => Self::Part(part::SPECIFIC, false),
        (Uri, "getSchemeSpecificPart", STRING) => Self::Part(part::SPECIFIC, true),
        (Uri, "getRawAuthority", STRING) => Self::Part(part::AUTHORITY, false),
        (Uri, "getAuthority", STRING) => Self::Part(part::AUTHORITY, true),
        (Uri, "getRawUserInfo", STRING) => Self::Part(part::USER_INFO, false),
        (Uri, "getUserInfo", STRING) => Self::Part(part::USER_INFO, true),
        (Uri, "getHost", STRING) => Self::Part(part::HOST, false),
        (Uri, "getRawPath", STRING) => Self::Part(part::PATH, false),
        (Uri, "getPath", STRING) => Self::Part(part::PATH, true),
        (Uri, "getRawQuery", STRING) => Self::Part(part::QUERY, false),
        (Uri, "getQuery", STRING) => Self::Part(part::QUERY, true),
        (Uri, "getRawFragment", STRING) => Self::Part(part::FRAGMENT, false),
        (Uri, "getFragment", STRING) => Self::Part(part::FRAGMENT, true),
        (Uri, "getPort", "()I") => Self::Port,
        (Uri, "isAbsolute", "()Z") => Self::Absolute,
        (Uri, "isOpaque", "()Z") => Self::Opaque,
        (Uri, "normalize", URI) => Self::Normalize,
        (Uri, "resolve", WITH_URI) => Self::Resolve(false),
        (Uri, "resolve", WITH_STRING) => Self::Resolve(true),
        (Uri, "relativize", WITH_URI) => Self::Relativize,
        (Uri, "compareTo", "(Ljava/net/URI;)I") => Self::Compare(false),
        (Uri, "compareTo", "(Ljava/lang/Object;)I") => Self::Compare(true),
        (Uri, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Uri, "hashCode", "()I") => Self::Hash,
        (Uri, "toURL", "()Ljava/net/URL;") => Self::ToUrl,
        (UriSyntax, "<init>", INIT) => Self::SyntaxConstructor(true),
        (UriSyntax, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::SyntaxConstructor(false),
        (UriSyntax, "getReason", STRING) => Self::SyntaxField(DETAIL_FIELD),
        (UriSyntax, "getInput", STRING) => Self::SyntaxField(INPUT),
        (UriSyntax, "getIndex", "()I") => Self::SyntaxField(INDEX),
        (UriSyntax, "getMessage", STRING) => Self::SyntaxMessage,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        Ok(match self {
            Self::Create | Self::Construct => {
                parse(matches!(self, Self::Create), class, linker, code)?
            }
            Self::ConstructServer => {
                construct_parts(class, 7, Import::UriServerParts, linker, code)?
            }
            Self::ConstructAuthority => {
                construct_parts(class, 5, Import::UriAuthorityParts, linker, code)?
            }
            Self::ConstructSpecific => {
                construct_parts(class, 3, Import::UriSpecificParts, linker, code)?
            }
            Self::ParseServer => {
                field_value(class, 0, 0, code);
                code.push(W::LocalSet(1));
                read_text(0, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::UriCheckServer)),
                    W::LocalSet(3),
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                syntax_error(class, 1, 2, 3, 4, linker, code)?;
                code.extend([W::LocalGet(4), W::Throw(TAG), W::End, W::LocalGet(0)]);
                vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]
            }
            Self::ConstructHost => {
                let initializer = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: "java/net/URI".into(),
                            name: "<init>".into(),
                            descriptor: SERVER_INIT.into(),
                        },
                        class,
                        class,
                    )?
                    .context("missing URI server constructor")?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::LocalGet(2),
                    W::I32Const(-1),
                    W::LocalGet(3),
                    W::RefNull(NULL_REF),
                    W::LocalGet(4),
                    W::Call(initializer),
                ]);
                Vec::new()
            }
            Self::Part(part, decoded) => {
                component(part, decoded, linker, code)?;
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(string),
                    W::End,
                ]);
                vec![PAYLOAD]
            }
            Self::Port => {
                let parts = linker.classes.load("[[C")?;
                field_value(class, 0, 1, code);
                code.extend([
                    W::RefTestNonNull(HeapType::Concrete(parts)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field_value(class, 0, 1, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(parts)),
                    W::Call(linker.import(Import::UriDerivedPort)),
                    W::Else,
                ]);
                read_text(0, linker, code)?;
                code.extend([W::Call(linker.import(Import::UriPort)), W::End]);
                Vec::new()
            }
            Self::Absolute | Self::Opaque => {
                let opaque = matches!(self, Self::Opaque);
                component(
                    if opaque { part::PATH } else { part::SCHEME },
                    false,
                    linker,
                    code,
                )?;
                code.push(W::RefIsNull);
                if !opaque {
                    code.push(W::I32Eqz);
                }
                Vec::new()
            }
            Self::Normalize | Self::Resolve(_) | Self::Relativize => {
                transform(class, self, linker, code)?
            }
            Self::Compare(bridge) => {
                let release = linker.classes.target_release();
                if release >= 17 {
                    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    let name = if release == 17 {
                        "<parameter1>"
                    } else {
                        "that"
                    };
                    let message = concat::word(
                        &format!("Cannot read field \"scheme\" because \"{name}\" is null"),
                        linker,
                    );
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        W::Call(message),
                        code,
                    );
                    code.push(W::End);
                } else {
                    nonnull(1, linker, code);
                }
                if bridge {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::ClassCastException),
                    ));
                    code.push(W::End);
                }
                for local in [0, 1] {
                    read_text(local, linker, code)?;
                    metadata(class, local, linker, code)?;
                }
                code.extend([
                    W::I32Const(i32::from(release)),
                    W::Call(linker.import(Import::UriCompare)),
                ]);
                Vec::new()
            }
            Self::Equals | Self::Hash => {
                let equal = matches!(self, Self::Equals);
                if equal {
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
                }
                read_text(0, linker, code)?;
                metadata(class, 0, linker, code)?;
                if equal {
                    read_text(1, linker, code)?;
                    metadata(class, 1, linker, code)?;
                } else {
                    code.extend([W::RefNull(ARRAY_HEAP), W::RefNull(ARRAY_HEAP)]);
                }
                code.push(W::Call(linker.import(Import::UriDerivedValue)));
                Vec::new()
            }
            Self::ToUrl => {
                nonnull(0, linker, code);
                let url = linker.builtin_instance(Builtin::Url);
                field(class, 1, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefTestNonNull(HeapType::Concrete(url)),
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
                component(part::SCHEME, false, linker, code)?;
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                let illegal = linker.exception(Builtin::IllegalArgumentException);
                let message = concat::word("URI is not absolute", linker);
                exceptions::throw_new_with_message(illegal, W::Call(message), code);
                code.push(W::End);
                field(class, 0, 0, code);
                code.extend([
                    W::Call(linker.resource_url_by_address()),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
                let construct = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: Builtin::Url.name().into(),
                            name: "<init>".into(),
                            descriptor: "(Ljava/lang/String;)V".into(),
                        },
                        url,
                        url,
                    )?
                    .expect("URL constructor");
                code.extend([W::StructNewDefault(url), W::LocalTee(1)]);
                field(class, 0, 0, code);
                code.extend([W::Call(construct), W::LocalGet(1)]);
                vec![PAYLOAD]
            }
            Self::SyntaxConstructor(indexed) => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                if indexed {
                    code.extend([
                        W::LocalGet(3),
                        W::I32Const(-1),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                }
                write_field(class, INPUT, W::LocalGet(1), code);
                write_field(class, DETAIL_FIELD, W::LocalGet(2), code);
                write_field(
                    class,
                    INDEX,
                    if indexed {
                        W::LocalGet(3)
                    } else {
                        W::I32Const(-1)
                    },
                    code,
                );
                Vec::new()
            }
            Self::SyntaxField(field) => {
                field_value(class, 0, field, code);
                Vec::new()
            }
            Self::SyntaxMessage => {
                field_value(class, 0, DETAIL_FIELD, code);
                field_value(class, 0, INDEX, code);
                code.extend([
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word(" at index ", linker)),
                    W::LocalGet(1),
                ]);
                let decimal = linker.call(
                    class,
                    &MethodRef {
                        class: "java/lang/Integer".into(),
                        name: "toString".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                code.extend([
                    W::Call(decimal),
                    W::Call(linker.concatenate_strings(2)),
                    W::Else,
                    W::Call(concat::word("", linker)),
                    W::End,
                    W::Call(concat::word(": ", linker)),
                ]);
                field_value(class, 0, INPUT, code);
                code.push(W::Call(linker.concatenate_strings(4)));
                vec![ValType::I32]
            }
        })
    }
}

fn parse<R: Read + Seek>(
    create: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = u32::from(!create);
    let index = input + 1;
    let reason = input + 2;
    let cause = input + 3;
    nonnull(input, linker, code);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(input, string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UriCheckVersioned)),
        W::LocalSet(reason),
        W::LocalSet(index),
        W::LocalGet(reason),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    syntax_error(class, input, index, reason, cause, linker, code)?;
    if create {
        code.extend([
            W::LocalGet(cause),
            W::Call(virtual_call(CHECKED, "getMessage", STRING, linker)?),
            W::LocalSet(reason),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(cause),
            W::LocalGet(reason),
            true,
        ));
    } else {
        code.push(W::LocalGet(cause));
    }
    code.extend([W::Throw(TAG), W::End]);
    if create {
        code.push(W::LocalGet(input));
        from_text(linker, code);
    } else {
        write_field(class, 0, W::LocalGet(input), code);
    }
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn construct_parts<R: Read + Seek>(
    class: u32,
    parameters: u32,
    operation: Import,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = parameters + 1;
    let index = input + 1;
    let reason = index + 1;
    let cause = reason + 1;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    for local in 1..=parameters {
        code.push(W::LocalGet(local));
        if matches!(operation, Import::UriServerParts) && local == 4 {
            continue;
        }
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(wasm_encoder::RefType {
                nullable: true,
                heap_type: ARRAY_HEAP,
            }))),
            W::RefNull(ARRAY_HEAP),
            W::Else,
        ]);
        code.extend(standard::text(local, string, chars));
        code.push(W::End);
    }
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(operation)),
        W::LocalSet(reason),
        W::LocalSet(index),
        W::StructNew(string),
        W::LocalSet(input),
        W::LocalGet(reason),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    syntax_error(class, input, index, reason, cause, linker, code)?;
    code.extend([W::LocalGet(cause), W::Throw(TAG), W::End]);
    write_field(class, 0, W::LocalGet(input), code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn syntax_error<R: Read + Seek>(
    class: u32,
    input: u32,
    index: u32,
    reason: u32,
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = linker.exception(CHECKED);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let initializer = linker
        .construct(
            class,
            &MethodRef {
                class: CHECKED.name().into(),
                name: "<init>".into(),
                descriptor: INIT.into(),
            },
            error,
            error,
        )?
        .context("missing URI syntax error constructor")?;
    code.extend([
        W::StructNewDefault(error),
        W::LocalTee(cause),
        W::LocalGet(input),
        W::LocalGet(reason),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalGet(index),
        W::Call(initializer),
    ]);
    Ok(())
}

fn transform<R: Read + Seek>(
    class: u32,
    operation: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let release = linker.classes.target_release();
    let reference = !matches!(operation, Method::Normalize);
    if reference {
        let string = matches!(operation, Method::Resolve(true));
        if release >= 17 {
            let message = if string {
                "Cannot invoke \"String.length()\" because \"this.input\" is null"
            } else if release == 17 {
                "Cannot invoke \"java.net.URI.isOpaque()\" because \"<parameter2>\" is null"
            } else {
                "Cannot invoke \"java.net.URI.isOpaque()\" because \"child\" is null"
            };
            code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
            let message = concat::word(message, linker);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::NullPointerException),
                W::Call(message),
                code,
            );
            code.push(W::End);
        } else {
            nonnull(1, linker, code);
        }
        if string {
            let create = linker.call(
                class,
                &MethodRef {
                    class: Uri.name().into(),
                    name: "create".into(),
                    descriptor: WITH_STRING.into(),
                },
                false,
            )?;
            code.extend([W::LocalGet(1), W::Call(create), W::LocalSet(1)]);
        }
    }
    let action = if reference { 2 } else { 1 };
    let text = action + 1;
    let parts = action + 2;
    let chars = linker.classes.load("[C")?;
    let pairs = linker.classes.load("[[C")?;
    let string = linker.runtime_string();

    read_text(0, linker, code)?;
    metadata(class, 0, linker, code)?;
    if reference {
        read_text(1, linker, code)?;
        metadata(class, 1, linker, code)?;
    } else {
        code.extend([W::RefNull(ARRAY_HEAP), W::RefNull(ARRAY_HEAP)]);
    }
    code.extend([
        W::I32Const(i32::from(release)),
        W::ArrayNewFixed {
            array_type_index: pairs,
            array_size: 0,
        },
        W::Call(linker.import(if matches!(operation, Method::Relativize) {
            Import::UriRelativize
        } else {
            Import::UriTransform
        })),
        W::LocalSet(parts),
        W::LocalSet(text),
        W::LocalTee(action),
        W::I32Const(part::REUSE_BASE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    if reference {
        code.extend([
            W::LocalGet(action),
            W::I32Const(part::REUSE_CHILD),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(text),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalGet(parts),
        W::StructNew(class),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn metadata<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parts = linker.classes.load("[[C")?;
    field_value(class, local, 1, code);
    code.extend([
        W::RefTestNonNull(HeapType::Concrete(parts)),
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
    ]);
    field_value(class, local, 1, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(parts)),
        W::Else,
        W::RefNull(ARRAY_HEAP),
        W::End,
    ]);
    Ok(())
}

fn component<R: Read + Seek>(
    part: i32,
    decoded: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let decode = if !decoded {
        0
    } else if linker.classes.target_release() == 8 {
        part::DECODE_PRESERVE_BRACKETS
    } else {
        part::DECODE_ALL
    };
    if part != part::ASCII {
        let uri = linker.classes.load_builtin(Builtin::Http(Uri));
        let parts = linker.classes.load("[[C")?;
        field_value(uri, 0, 1, code);
        code.extend([
            W::RefTestNonNull(HeapType::Concrete(parts)),
            W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        ]);
        field_value(uri, 0, 1, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(parts)),
            W::I32Const(part),
            W::I32Const(decode),
            W::Call(linker.import(Import::UriDerivedComponent)),
            W::Else,
        ]);
    }
    read_text(0, linker, code)?;
    code.extend([
        W::I32Const(part),
        W::I32Const(decode),
        W::Call(linker.import(Import::UriComponent)),
    ]);
    if part != part::ASCII {
        code.push(W::End);
    }
    Ok(())
}

pub(in crate::wasm::bytecode) fn read_text<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let uri = linker.classes.load_builtin(Builtin::Http(Uri));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    field_value(uri, local, 0, code);
    code.extend(standard::backing(string, chars));
    Ok(())
}

pub(super) fn request_text<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read_text(local, linker, code)?;
    let uri = linker.classes.load_builtin(Builtin::Http(Uri));
    metadata(uri, local, linker, code)?;
    code.push(W::Call(linker.import(Import::UriHttpAddress)));
    Ok(())
}

fn write_field(class: u32, field_index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn field_value(class: u32, local: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

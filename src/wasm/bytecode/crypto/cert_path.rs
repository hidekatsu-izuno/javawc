//! Immutable X.509 certification paths and encoding through OpenSSL.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PROTECTED, PUBLIC};
use crate::wasm::archive_runtime::crypto::certificate_block as block;
use crate::wasm::bytecode::{
    builder::TextBuilder,
    collections::{self, Class as Collection},
    concat::word,
    documents::{nonnull, virtual_call},
    exceptions::{self, TAG},
    instant::static_call,
};

use super::{
    Builtin, Class, EXTERN, Import, Linker, PAYLOAD, STRING, cast, field, instance,
    key_selection::{ChainLocals, prepare_chain},
};

pub(super) const BASE_FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const X509_FIELDS: &[ValType] = &[PAYLOAD];
const CERTIFICATES: u32 = 1;
const BASE: Builtin = Builtin::Crypto(Class::CertPath);
const LIST: Builtin = Builtin::Collections(Collection::List);
const LISTS: Builtin = Builtin::Collections(Collection::Collections);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const ITERATE: &str = "()Ljava/util/Iterator;";
const CERTS: &str = "()Ljava/util/List;";
const ARRAY: &str = "[Ljava/security/cert/X509Certificate;";
const ARRAY_API: Builtin = Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays);
const CERT_ERROR: Builtin = Builtin::Crypto(Class::CertificateException);
const ENCODE_ERROR: Builtin = Builtin::Crypto(Class::CertificateEncodingException);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Init,
    Field(u32),
    Equals,
    Hash,
    Display,
    Encodings,
    FromList,
    Decode(bool),
    Encode(bool),
    Representation,
    Substitute(bool, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::CertPathRep | Class::CertificateRep, "<init>", "(Ljava/lang/String;[B)V") => Self::Representation,
        (Class::CertPathRep | Class::CertificateRep, "readResolve", "()Ljava/lang/Object;") => Self::Substitute(class == Class::CertPathRep, true),
        (Class::CertPath | Class::Certificate, "writeReplace", "()Ljava/lang/Object;") => Self::Substitute(class == Class::CertPath, false),
        (Class::CertPath, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (Class::CertPath, "getType", STRING) => Self::Field(0),
        (Class::CertPath, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::CertPath, "hashCode", "()I") => Self::Hash,
        (Class::CertPath, "toString", STRING) => Self::Display,
        (Class::CertPath, "getCertificates", CERTS) => Self::Abstract,
        (Class::CertPath, "getEncodings", ITERATE) => Self::Abstract,
        (Class::CertPath, "getEncoded", "()[B" | "(Ljava/lang/String;)[B") => Self::Abstract,
        (Class::X509CertPath, "getCertificates", CERTS) => Self::Field(CERTIFICATES),
        (Class::X509CertPath, "getEncodings", ITERATE) => Self::Encodings,
        (Class::X509CertPath, "getEncoded", "()[B" | "(Ljava/lang/String;)[B") => Self::Encode(_descriptor != "()[B"),
        (Class::X509Factory, "engineGetCertPathEncodings", ITERATE) => Self::Encodings,
        (Class::X509Factory, "engineGenerateCertPath", "(Ljava/util/List;)Ljava/security/cert/CertPath;") => Self::FromList,
        (Class::X509Factory, "engineGenerateCertPath", "(Ljava/io/InputStream;)Ljava/security/cert/CertPath;") => Self::Decode(false),
        (Class::X509Factory, "engineGenerateCertPath", "(Ljava/io/InputStream;Ljava/lang/String;)Ljava/security/cert/CertPath;") => Self::Decode(true),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init | Self::Representation | Self::Substitute(..) => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Representation => {
                super::set_field(class, 0, [W::LocalGet(1)], code);
                super::set_field(class, 1, [W::LocalGet(2)], code);
            }
            Self::Substitute(path, read) => return substitute(class, path, read, linker, code),
            Self::Init => {
                super::set_field(class, 0, [W::LocalGet(1)], code);
            }
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Equals => equal(class, linker, code)?,
            Self::Hash => {
                field(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "hashCode", "()I", linker)?),
                    W::I32Const(31),
                    W::I32Mul,
                    W::LocalGet(0),
                    W::Call(virtual_call(BASE, "getCertificates", CERTS, linker)?),
                    W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                    W::I32Add,
                ]);
            }
            Self::Display => return display(class, linker, code),
            Self::Encodings => {
                let strings = linker.classes.load("[Ljava/lang/String;")?;
                code.extend([
                    W::Call(word("PkiPath", linker)),
                    W::Call(word("PKCS7", linker)),
                    W::ArrayNewFixed {
                        array_type_index: strings,
                        array_size: 2,
                    },
                ]);
                as_list(class, linker, code)?;
                unmodifiable_list(class, linker, code)?;
                code.push(W::Call(virtual_call(LIST, "iterator", ITERATE, linker)?));
            }
            Self::FromList => return from_list(class, linker, code),
            Self::Decode(named) => return decode(class, named, linker, code),
            Self::Encode(named) => return encode(class, named, linker, code),
        }
        Ok(Vec::new())
    }
}

fn equal<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(linker.builtin_instance(BASE))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let get_type = virtual_call(BASE, "getType", STRING, linker)?;
    let get_list = virtual_call(BASE, "getCertificates", CERTS, linker)?;
    field(class, 0, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(get_type),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(get_list),
        W::LocalGet(1),
        W::Call(get_list),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}

fn display<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TEXT: u32 = 1;
    const ITER: u32 = 2;
    const INDEX: u32 = 3;
    const SEPARATOR: &str = "=========================================================Certificate ";
    let builder = TextBuilder::start(TEXT, linker, code)?;
    let get_list = virtual_call(BASE, "getCertificates", CERTS, linker)?;
    let iterator = virtual_call(LIST, "iterator", ITERATE, linker)?;
    let size = virtual_call(LIST, "size", "()I", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", linker)?;
    let int_string = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let cert_string = virtual_call(Builtin::Object, "toString", STRING, linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(get_list),
        W::Call(iterator),
        W::LocalSet(ITER),
    ]);
    builder.append([W::Call(word("\n", linker))], code);
    builder.append(
        [
            W::LocalGet(0),
            cast(class),
            W::StructGet {
                struct_type_index: class,
                field_index: 0,
            },
        ],
        code,
    );
    builder.append([W::Call(word(" Cert Path: length = ", linker))], code);
    builder.append(
        [
            W::LocalGet(0),
            W::Call(get_list),
            W::Call(size),
            W::Call(int_string),
        ],
        code,
    );
    builder.append([W::Call(word(".\n[\n", linker))], code);
    code.extend([
        W::I32Const(1),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    builder.append([W::Call(word(SEPARATOR, linker))], code);
    builder.append([W::LocalGet(INDEX), W::Call(int_string)], code);
    builder.append([W::Call(word(" start.\n", linker))], code);
    builder.append(
        [W::LocalGet(ITER), W::Call(next), W::Call(cert_string)],
        code,
    );
    builder.append([W::Call(word("\n", linker))], code);
    builder.append([W::Call(word(SEPARATOR, linker))], code);
    builder.append([W::LocalGet(INDEX), W::Call(int_string)], code);
    builder.append([W::Call(word(" end.\n\n\n", linker))], code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    builder.append([W::Call(word("\n]", linker))], code);
    builder.finish(code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn as_list<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        caller,
        ARRAY_API,
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?));
    Ok(())
}

pub(in crate::wasm::bytecode) fn make_path<R: Read + Seek>(
    caller: u32,
    list: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::Call(word("X.509", linker)), W::LocalGet(list)]);
    unmodifiable_list(caller, linker, code)?;
    code.push(W::StructNew(instance(Class::X509CertPath, linker)));
    Ok(())
}

fn unmodifiable_list<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        caller,
        LISTS,
        "unmodifiableList",
        "(Ljava/util/List;)Ljava/util/List;",
        linker,
    )?));
    Ok(())
}

fn from_list<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const CERT: u32 = 3;
    let x509 = instance(Class::X509Certificate, linker);
    let (copy, init) = collections::constructor(
        caller,
        Builtin::Collections(Collection::ArrayList),
        "(Ljava/util/Collection;)V",
        linker,
    )?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(LIST, "iterator", ITERATE, linker)?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(virtual_call(
            ITERATOR,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(CERT),
        W::RefTestNonNull(HeapType::Concrete(x509)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    nonnull(CERT, linker, code);
    code.extend([
        W::Call(word("List is not all X509Certificates: ", linker)),
        W::LocalGet(CERT),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", STRING, linker)?),
        W::Call(virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(CERT),
    ]);
    exceptions::throw_new_with_message(linker.exception(CERT_ERROR), W::LocalGet(CERT), code);
    code.extend([
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(copy),
        W::LocalTee(ITER),
        W::LocalGet(1),
        W::Call(init),
    ]);
    make_path(caller, ITER, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn select_encoding<R: Read + Seek>(
    name: Option<u32>,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let Some(name) = name else {
        code.push(W::I32Const(0));
        return Ok(());
    };
    nonnull(name, linker, code);
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(name),
        W::Call(word("PkiPath", linker)),
        W::Call(equals),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(name),
        W::Call(word("PKCS7", linker)),
        W::Call(equals),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    fail(error, "unsupported encoding", linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn fail<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(error);
    exceptions::throw_new_with_message(class, W::Call(word(message, linker)), code);
}

fn decode<R: Read + Seek>(
    caller: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let encoding = if named { 3 } else { 2 };
    let scratch = encoding + 1;
    let buffer = scratch + 1;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(CERT_ERROR, "Missing input stream", linker, code);
    code.push(W::End);
    read_block(scratch, CERT_ERROR, false, linker, code)?;
    select_encoding(named.then_some(2), CERT_ERROR, linker, code)?;
    code.extend([W::LocalSet(encoding), W::LocalGet(buffer), W::RefAsNonNull]);
    code.extend([
        W::LocalGet(encoding),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(ARRAY)?),
        W::RefNull(HeapType::EXTERN),
        W::StructNew(instance(Class::CertificateImpl, linker)),
        W::Call(linker.import(Import::CertificatePathDecode)),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(
        CERT_ERROR,
        "Could not parse certification path",
        linker,
        code,
    );
    code.extend([W::End, W::LocalGet(scratch)]);
    as_list(caller, linker, code)?;
    code.push(W::LocalSet(scratch));
    make_path(caller, scratch, linker, code)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        EXTERN,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn read_block<R: Read + Seek>(
    scratch: u32,
    failure: Builtin,
    allow_empty: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (buffer, request, received) = (scratch + 1, scratch + 2, scratch + 3);
    let array = linker.classes.load("[B")?;
    let read = virtual_call(Builtin::InputStream, "read", "()I", linker)?;
    let bulk = virtual_call(Builtin::InputStream, "read", "([BII)I", linker)?;
    let start = linker.import(Import::CertificateBlockStart);
    let feed = linker.import(Import::CertificateBlockFeed);
    code.extend([
        W::I32Const(block::BUFFER_SIZE),
        W::ArrayNewDefault(array),
        W::LocalSet(scratch),
        W::Call(start),
        W::LocalSet(buffer),
        W::I32Const(1),
        W::LocalSet(request),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(request),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(1),
        W::Call(read),
        W::LocalTee(received),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
        W::LocalGet(scratch),
        cast(array),
        W::I32Const(0),
        W::LocalGet(received),
        W::ArraySet(array),
        W::I32Const(1),
        W::End,
        W::Else,
        W::LocalGet(1),
        W::LocalGet(scratch),
        W::I32Const(0),
        W::LocalGet(request),
        W::Call(bulk),
        W::End,
        W::LocalTee(received),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(request),
        W::Br(1),
        W::End,
        W::LocalGet(buffer),
        W::RefAsNonNull,
        W::LocalGet(scratch),
        cast(array),
        W::LocalGet(received),
        W::Call(feed),
        W::LocalTee(request),
        W::I32Const(0),
        W::I32GtS,
        W::BrIf(0),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
        W::LocalGet(scratch),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getMessage",
            STRING,
            linker,
        )?),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(linker.exception(failure), W::LocalGet(scratch), code);
    code.push(W::End);
    for (error, message) in [
        (block::EMPTY, "Empty input"),
        (block::MISSING_TAG, "BER/DER tag info absent"),
        (block::MISSING_LENGTH, "BER/DER length info absent"),
        (block::INCOMPLETE_LENGTH, "Incomplete BER/DER length info"),
        (block::INCOMPLETE_CONTENT, "Incomplete BER/DER data"),
        (block::LENGTH_TOO_LARGE, "Invalid BER/DER data (too huge?)"),
        (block::MULTI_OCTET_TAG, "Multi octets tag not supported"),
        (
            block::INDEFINITE_PRIMITIVE,
            "Non constructed encoding must have definite length",
        ),
        (block::PEM, "Invalid PEM encoding"),
    ] {
        if allow_empty && error == block::EMPTY {
            continue;
        }
        code.extend([
            W::LocalGet(request),
            W::I32Const(error),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        fail(failure, message, linker, code);
        code.push(W::End);
    }
    Ok(())
}

fn encode<R: Read + Seek>(
    class: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let encoding = if named { 2 } else { 1 };
    let source = encoding + 1;
    let bytes = source + 6;
    select_encoding(named.then_some(1), ENCODE_ERROR, linker, code)?;
    code.push(W::LocalSet(encoding));
    field(class, CERTIFICATES, 0, code);
    let to_array = virtual_call(
        LIST,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(ARRAY)?),
        W::Call(to_array),
        W::LocalSet(source),
    ]);
    prepare_chain(
        ChainLocals {
            source,
            prepared: source + 1,
            count: source + 2,
            index: source + 3,
            certificate: source + 4,
            handle: source + 5,
        },
        linker,
        code,
    )?;
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(encoding),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::Call(linker.import(Import::CertificatePathEncode)),
        W::LocalSet(bytes),
        W::LocalTee(encoding),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    fail(ENCODE_ERROR, "Duplicate Certificate", linker, code);
    code.extend([W::End, W::LocalGet(encoding), W::If(BlockType::Empty)]);
    fail(
        ENCODE_ERROR,
        "Could not encode certification path",
        linker,
        code,
    );
    code.extend([W::End, W::LocalGet(bytes)]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        EXTERN,
        PAYLOAD,
    ])
}

// Object streams carry the standard type name and encoded bytes. Resolving
// the proxy goes through the same CertificateFactory as application code.
fn substitute<R: Read + Seek>(
    class: u32,
    path: bool,
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let api = if path {
        BASE
    } else {
        Builtin::Crypto(Class::Certificate)
    };
    let factory = Builtin::Crypto(Class::CertificateFactory);
    let rep = Builtin::Crypto(if path {
        Class::CertPathRep
    } else {
        Class::CertificateRep
    });
    const TYPE: u32 = 1;
    const TEMP: u32 = 2;
    const CAUSE: u32 = 3;
    const TEXT: u32 = 4;
    if read {
        field(class, 0, 0, code);
    } else {
        code.extend([
            LocalGet(0),
            Call(virtual_call(api, "getType", STRING, linker)?),
        ]);
    }
    code.push(LocalSet(TYPE));
    exceptions::open_catch(code);
    code.push(LocalGet(TYPE));
    if read {
        let (stream, init) =
            collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", linker)?;
        code.extend([
            Call(static_call(
                class,
                factory,
                "getInstance",
                "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;",
                linker,
            )?),
            StructNewDefault(stream),
            LocalTee(TEMP),
        ]);
        field(class, 1, 0, code);
        let (method, desc) = if path {
            (
                "generateCertPath",
                "(Ljava/io/InputStream;)Ljava/security/cert/CertPath;",
            )
        } else {
            (
                "generateCertificate",
                "(Ljava/io/InputStream;)Ljava/security/cert/Certificate;",
            )
        };
        code.extend([
            Call(init),
            LocalGet(TEMP),
            Call(virtual_call(factory, method, desc, linker)?),
        ]);
    } else {
        code.extend([
            LocalGet(0),
            Call(virtual_call(api, "getEncoded", "()[B", linker)?),
            StructNew(linker.builtin_instance(rep)),
        ]);
    }
    code.push(Return);
    exceptions::close_catch(code);
    code.extend([
        LocalTee(CAUSE),
        RefTestNonNull(HeapType::Concrete(linker.exception(CERT_ERROR))),
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(CAUSE),
        Throw(TAG),
        End,
    ]);
    let builder = TextBuilder::start(TEXT, linker, code)?;
    let title = if path {
        "java.security.cert.CertPath: "
    } else {
        "java.security.cert.Certificate: "
    };
    builder.append([Call(word(title, linker))], code);
    builder.append([LocalGet(TYPE)], code);
    if !path {
        builder.append([Call(word(": ", linker))], code);
        builder.append(
            [
                LocalGet(CAUSE),
                Call(virtual_call(
                    Builtin::Throwable,
                    "getMessage",
                    STRING,
                    linker,
                )?),
            ],
            code,
        );
    }
    let error = Builtin::IoException(exceptions::io::Class::NotSerializable);
    let (ty, init) = collections::constructor(class, error, "(Ljava/lang/String;)V", linker)?;
    code.extend([StructNewDefault(ty), LocalTee(TEMP)]);
    builder.finish(code);
    code.extend([Call(init), LocalGet(TEMP)]);
    if path {
        code.extend([
            LocalGet(CAUSE),
            Call(virtual_call(
                Builtin::Throwable,
                "initCause",
                "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
                linker,
            )?),
        ]);
    }
    code.push(Throw(TAG));
    Ok(vec![PAYLOAD; 4])
}

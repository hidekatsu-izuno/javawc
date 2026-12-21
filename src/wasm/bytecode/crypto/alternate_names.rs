//! X.509 alternative names as Java collections of generalized-name entries.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC},
    wasm::bytecode::{
        arrays::ARRAY_HEAP, boxing::Primitive, collections, concat::word, documents::virtual_call,
        exceptions, instant::static_call, link::NULL_REF, standard,
    },
};

use super::{Builtin, Class, Import, Linker, PAYLOAD, native};

const COLLECTION: &str = "()Ljava/util/Collection;";
const EXTENSION: &str = "(Ljava/lang/String;)[B";
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const COLLECTIONS: Builtin = Builtin::Collections(collections::Class::Collections);
const HANDLE: u32 = 1;
const COUNT: u32 = 2;
const NAMES: u32 = 3;
const INDEX: u32 = 4;
const ENTRY: u32 = 5;
const KIND: u32 = 6;
const TEXT: u32 = 7;
const VALUE: u32 = 8;
const OID: u32 = 9;
const EXTRA_TEXT: u32 = 10;
const EXTRA_VALUE: u32 = 11;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Names { issuer: bool, native: bool },
    Extension,
    Oids(i32),
    Abstract,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::X509Certificate | Class::CertificateImpl, "getSubjectAlternativeNames" | "getIssuerAlternativeNames", COLLECTION) =>
            Self::Names { issuer: name == "getIssuerAlternativeNames", native: class == Class::CertificateImpl },
        (Class::X509Extension, "getCriticalExtensionOIDs" | "getNonCriticalExtensionOIDs", "()Ljava/util/Set;") => Self::Abstract,
        (Class::X509Extension, "hasUnsupportedCriticalExtension", "()Z") => Self::Abstract,
        (Class::CertificateImpl, "getCriticalExtensionOIDs" | "getNonCriticalExtensionOIDs", "()Ljava/util/Set;") => Self::Oids(i32::from(name=="getCriticalExtensionOIDs")),
        (Class::CertificateImpl, "hasUnsupportedCriticalExtension", "()Z") => Self::Oids(3),
        (Class::CertificateImpl | Class::X509Certificate, "getExtendedKeyUsage", "()Ljava/util/List;") => Self::Oids(if class==Class::CertificateImpl {2} else {4}),
        (Class::X509Extension, "getExtensionValue", EXTENSION) => Self::Abstract,
        (Class::CertificateImpl, "getExtensionValue", EXTENSION) => Self::Extension,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Names { issuer, native } => names(class, issuer, native, linker, code),
            Self::Oids(mode) => oids(class, mode, linker, code),
            Self::Extension => {
                native(class, code);
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
                    W::RefNull(ARRAY_HEAP),
                    W::Else,
                ]);
                code.extend(standard::text(
                    1,
                    linker.runtime_string(),
                    linker.classes.load("[C")?,
                ));
                code.push(W::End);
                template(linker.classes.load("[B")?, code);
                code.push(W::Call(linker.import(Import::CertificateExtensionValue)));
                Ok(Vec::new())
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Ok(Vec::new())
            }
        }
    }
}

fn names<R: Read + Seek>(
    class: u32,
    issuer: bool,
    own_handle: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    if own_handle {
        native(class, code);
        code.push(W::RefNull(ARRAY_HEAP));
    } else {
        let extension = virtual_call(
            Builtin::Crypto(Class::X509Extension),
            "getExtensionValue",
            EXTENSION,
            linker,
        )?;
        code.extend([
            W::RefNull(RefType::EXTERNREF.heap_type),
            W::LocalGet(0),
            W::Call(word(if issuer { "2.5.29.18" } else { "2.5.29.17" }, linker)),
            W::Call(extension),
            W::RefCastNullable(ARRAY_HEAP),
        ]);
    }
    code.extend([
        W::I32Const(i32::from(issuer)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::CertificateAltNames)),
        W::LocalSet(COUNT),
        W::LocalSet(HANDLE),
        W::LocalGet(COUNT),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(-2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    read_entry(W::I32Const(-1), [bytes, chars], linker, code);
    parsing_error(string, linker, code);
    code.push(W::End);
    append_entries(class, string, [bytes, chars], true, linker, code)?;
    Ok(name_locals())
}

// Selectors return a fresh mutable copy, preserving the supplied String or DER encoding.
pub(super) fn selector_names<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    super::field(class, slot, 0, code);
    code.extend([
        W::LocalTee(HANDLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::Call(linker.import(Import::SelectorNameCount)),
        W::LocalSet(COUNT),
    ]);
    let arrays = [linker.classes.load("[B")?, linker.classes.load("[C")?];
    append_entries(class, linker.runtime_string(), arrays, false, linker, code)?;
    Ok(name_locals())
}

fn name_locals() -> Vec<ValType> {
    vec![
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ]
}

fn read_entry<R: Read + Seek>(
    index: W<'static>,
    [bytes, chars]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(HANDLE), W::RefAsNonNull, index]);
    template(bytes, code);
    template(chars, code);
    code.push(W::Call(linker.import(Import::CertificateAltName)));
    code.extend([EXTRA_VALUE, EXTRA_TEXT, OID, VALUE, TEXT, KIND].map(W::LocalSet));
}

fn append_entries<R: Read + Seek>(
    from: u32,
    string: u32,
    arrays: [u32; 2],
    immutable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = linker.builtin_instance(LIST);
    let init = linker
        .construct(
            from,
            &MethodRef {
                class: LIST.name().into(),
                name: "<init>".into(),
                descriptor: "(I)V".into(),
            },
            list,
            list,
        )?
        .expect("ArrayList capacity constructor");
    let append = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    let boxed = linker.wrapper_factory(Primitive::Int);
    let immutable_entry = static_call(
        from,
        COLLECTIONS,
        "unmodifiableList",
        "(Ljava/util/List;)Ljava/util/List;",
        linker,
    )?;
    let immutable_names = static_call(
        from,
        COLLECTIONS,
        "unmodifiableCollection",
        "(Ljava/util/Collection;)Ljava/util/Collection;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(NAMES),
        W::LocalGet(COUNT),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    read_entry(W::LocalGet(INDEX), arrays, linker, code);
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(ENTRY),
        W::I32Const(2),
        W::Call(init),
        W::LocalGet(ENTRY),
        W::LocalGet(KIND),
        W::Call(boxed),
        W::Call(append),
        W::Drop,
        W::LocalGet(ENTRY),
    ]);
    value(string, TEXT, VALUE, code);
    code.extend([
        W::Call(append),
        W::Drop,
        W::LocalGet(OID),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::LocalGet(OID),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::Call(append),
        W::Drop,
        W::LocalGet(ENTRY),
    ]);
    value(string, EXTRA_TEXT, EXTRA_VALUE, code);
    code.extend([
        W::Call(append),
        W::Drop,
        W::End,
        W::LocalGet(NAMES),
        W::LocalGet(ENTRY),
    ]);
    if immutable {
        code.push(W::Call(immutable_entry));
    }
    code.extend([
        W::Call(append),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(NAMES),
    ]);
    if immutable {
        code.push(W::Call(immutable_names));
    }
    Ok(())
}

fn template(array: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
}

fn parsing_error<R: Read + Seek>(string: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(VALUE),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::LocalSet(VALUE),
        W::Call(word("java.io.IOException: ", linker)),
        W::LocalGet(VALUE),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(EXTRA_VALUE),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IOException),
        W::RefNull(NULL_REF),
        W::LocalGet(VALUE),
        false,
    ));
    code.push(W::LocalSet(ENTRY));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Crypto(Class::CertificateParsingException)),
        W::LocalGet(ENTRY),
        W::LocalGet(EXTRA_VALUE),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
}

fn value(string: u32, is_text: u32, data: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(is_text),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(data),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(string),
        W::Else,
        W::LocalGet(data),
        W::End,
    ]);
}

pub(super) fn oids<R: Read + Seek>(
    class: u32,
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if mode == 4 {
        let ext = virtual_call(
            Builtin::Crypto(Class::X509Extension),
            "getExtensionValue",
            EXTENSION,
            linker,
        )?;
        code.extend([
            W::RefNull(RefType::EXTERNREF.heap_type),
            W::LocalGet(0),
            W::Call(word("2.5.29.37", linker)),
            W::Call(ext),
            W::RefCastNullable(ARRAY_HEAP),
        ]);
    } else {
        native(class, code);
        code.push(W::RefNull(ARRAY_HEAP));
    }
    code.extend([
        W::I32Const(
            mode + match linker.classes.builtin(class) {
                Some(Builtin::Crypto(Class::X509CrlImpl)) => 10,
                Some(Builtin::Crypto(Class::CrlEntryImpl)) => 20,
                _ => 0,
            },
        ),
        W::Call(linker.import(Import::CertificateExtensionOids)),
        W::LocalSet(COUNT),
        W::LocalSet(HANDLE),
    ]);
    let mut locals = vec![ValType::Ref(RefType::EXTERNREF), ValType::I32];
    if mode == 3 {
        code.push(W::LocalGet(COUNT));
        return Ok(locals);
    }
    if mode == 4 {
        code.extend([
            W::LocalGet(COUNT),
            W::I32Const(-2),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        super::cert_path::fail(
            Builtin::Crypto(Class::CertificateParsingException),
            "Invalid extended key usage",
            linker,
            code,
        );
        code.push(W::End);
    }
    let container = if mode >= 2 {
        LIST
    } else {
        Builtin::Collections(collections::Class::HashSet)
    };
    let (kind, init) = collections::constructor(class, container, "()V", linker)?;
    let add = virtual_call(container, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::StructNewDefault(kind),
        W::LocalTee(NAMES),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    read_entry(
        W::LocalGet(INDEX),
        [linker.classes.load("[B")?, linker.classes.load("[C")?],
        linker,
        code,
    );
    code.extend([
        W::LocalGet(NAMES),
        W::LocalGet(VALUE),
        W::RefCastNonNull(ARRAY_HEAP),
        W::StructNew(linker.runtime_string()),
        W::Call(add),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(NAMES),
    ]);
    if mode >= 2 {
        code.push(W::Call(static_call(
            class,
            COLLECTIONS,
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            linker,
        )?));
    }
    locals.extend([
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ]);
    Ok(locals)
}

//! Security service metadata and case-insensitive attribute names.

mod instance;
mod support;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PUBLIC};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::{object_string, word},
    documents::{field, nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};

use super::{Class, permission};

pub(super) const PROVIDER: u32 = 0;
pub(super) const TYPE: u32 = 1;
pub(super) const ALGORITHM: u32 = 2;
pub(super) const IMPLEMENTATION: u32 = 3;
pub(super) const ALIASES: u32 = 4;
pub(super) const ATTRIBUTES: u32 = 5;
const PARAMETER_USE: u32 = 6;
const SUPPORTED_FORMATS: u32 = 7;
const SUPPORTED_CLASSES: u32 = 8;
const KEY_ATTRIBUTES_INITIALIZED: u32 = 9;
const REGISTERED: u32 = 10;
const IMPLEMENTATION_CLASS: u32 = 11;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];
pub(super) const ATTRIBUTE_FIELDS: &[ValType] = &[PAYLOAD; 2];

const STRING: &str = "()Ljava/lang/String;";
const OBJECT: &str = "()Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const MAP: Builtin = Builtin::Collections(Collection::Map);
const LIST: Builtin = Builtin::Collections(Collection::List);
const HASH_MAP: Builtin = Builtin::Collections(Collection::HashMap);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const ATTRIBUTE: Builtin = Builtin::SecurityDomain(Class::ServiceAttribute);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Construct,
    Field(u32),
    ReadAttribute,
    Describe,
    SupportsParameter,
    NewInstance,
    AttributeHash,
    AttributeEqual,
    AttributeText,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::ProviderService, "<init>", "(Ljava/security/Provider;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/util/List;Ljava/util/Map;)V") => Self::Construct,
        (Class::ProviderService, "getProvider", "()Ljava/security/Provider;") => Self::Field(PROVIDER),
        (Class::ProviderService, "getType", STRING) => Self::Field(TYPE),
        (Class::ProviderService, "getAlgorithm", STRING) => Self::Field(ALGORITHM),
        (Class::ProviderService, "getClassName", STRING) => Self::Field(IMPLEMENTATION),
        (Class::ProviderService, "getAttribute", "(Ljava/lang/String;)Ljava/lang/String;") => Self::ReadAttribute,
        (Class::ProviderService, "toString", STRING) => Self::Describe,
        (Class::ProviderService, "supportsParameter", "(Ljava/lang/Object;)Z") => Self::SupportsParameter,
        (Class::ProviderService, "newInstance", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::NewInstance,
        (Class::ServiceAttribute, "hashCode", "()I") => Self::AttributeHash,
        (Class::ServiceAttribute, "equals", "(Ljava/lang/Object;)Z") => Self::AttributeEqual,
        (Class::ServiceAttribute, "toString", STRING) => Self::AttributeText,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Field(_) | Self::ReadAttribute) {
                FINAL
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
            Self::Construct => return construct(class, linker, code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::ReadAttribute => {
                nonnull(1, linker, code);
                field(class, ATTRIBUTES, 0, code);
                attribute_key(1, linker, code)?;
                code.push(W::Call(virtual_call(MAP, "get", GET, linker)?));
            }
            Self::Describe => return describe(class, linker, code),
            Self::SupportsParameter => return support::emit(class, linker, code),
            Self::NewInstance => return instance::emit(class, linker, code),
            Self::AttributeHash => {
                field(class, 1, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
            Self::AttributeText => field(class, 0, 0, code),
            Self::AttributeEqual => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, 1, 0, code);
                field(class, 1, 1, code);
                code.extend([
                    W::Call(linker.string_equals()),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for argument in 1..=4 {
        nonnull(argument, linker, code);
    }
    let (map, init_map) = collections::constructor(class, HASH_MAP, "()V", linker)?;
    let (list, init_list) =
        collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", linker)?;
    let empty_list = static_call(
        class,
        Builtin::Collections(Collection::Collections),
        "emptyList",
        "()Ljava/util/List;",
        linker,
    )?;
    canonical_type(2, 7, 11, linker, code)?;
    permission::store(class, PARAMETER_USE, 0, W::LocalGet(11), code);
    for (slot, argument) in [
        (PROVIDER, 1),
        (TYPE, 2),
        (ALGORITHM, 3),
        (IMPLEMENTATION, 4),
    ] {
        permission::store(class, slot, 0, W::LocalGet(argument), code);
    }
    code.extend([
        W::LocalGet(5),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(empty_list),
        W::Else,
        W::StructNewDefault(list),
        W::LocalTee(7),
        W::LocalGet(5),
        W::Call(init_list),
        W::LocalGet(7),
        W::End,
        W::LocalSet(7),
    ]);
    permission::store(class, ALIASES, 0, W::LocalGet(7), code);
    code.extend([W::StructNewDefault(map), W::LocalTee(7), W::Call(init_map)]);
    permission::store(class, ATTRIBUTES, 0, W::LocalGet(7), code);
    copy_attributes(linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn canonical_type<R: Read + Seek>(
    value: u32,
    folded: u32,
    parameter_use: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ENGINES: &[&str] = &[
        "AlgorithmParameterGenerator",
        "AlgorithmParameters",
        "KeyFactory",
        "KeyPairGenerator",
        "KeyStore",
        "MessageDigest",
        "SecureRandom",
        "CertificateFactory",
        "CertPathBuilder",
        "CertPathValidator",
        "CertStore",
        "ExemptionMechanism",
        "KeyGenerator",
        "SecretKeyFactory",
        "KeyManagerFactory",
        "SSLContext",
        "TrustManagerFactory",
        "GssApiMechanism",
        "SaslClientFactory",
        "SaslServerFactory",
        "Policy",
        "Configuration",
        "XMLSignatureFactory",
        "KeyInfoFactory",
        "TransformService",
        "TerminalFactory",
    ];
    change_case(value, false, linker, code)?;
    code.extend([W::LocalSet(folded), W::Block(BlockType::Empty)]);
    let release = linker.classes.target_release();
    let equals = linker.string_equals();
    let engines_without_keys = ENGINES
        .iter()
        .copied()
        .chain((release >= 25).then_some("KDF"));
    let engines_with_keys = ["Signature", "Cipher", "Mac", "KeyAgreement"]
        .into_iter()
        .chain((release >= 21).then_some("KEM"));
    for (engine, usage) in engines_without_keys
        .map(|name| (name, 1))
        .chain(engines_with_keys.map(|name| (name, 2)))
    {
        let lowercase = word(&engine.to_ascii_lowercase(), linker);
        let canonical = word(engine, linker);
        code.extend([
            W::LocalGet(folded),
            W::Call(lowercase),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        if release <= 11 {
            code.push(W::I32Const(usage));
        } else {
            code.extend([
                W::I32Const(usage),
                W::I32Const(0),
                W::LocalGet(value),
                W::Call(canonical),
                W::Call(equals),
                W::LocalGet(value),
                W::Call(lowercase),
                W::Call(equals),
                W::I32Or,
                W::Select,
            ]);
        }
        code.extend([
            W::LocalSet(parameter_use),
            W::Call(canonical),
            W::LocalSet(value),
            W::Br(1),
            W::End,
        ]);
    }
    code.push(W::End);
    Ok(())
}

fn copy_attributes<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let iterator = Builtin::Collections(Collection::Iterator);
    let entry = Builtin::Collections(Collection::MapEntry);
    let string = linker.runtime_string();
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(6),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(6),
        W::Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", linker)?),
        W::Call(virtual_call(
            Builtin::Collections(Collection::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(8),
        W::Loop(BlockType::Empty),
        W::LocalGet(8),
        W::Call(virtual_call(iterator, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(8),
        W::Call(virtual_call(iterator, "next", OBJECT, linker)?),
        W::LocalTee(9),
        W::Call(virtual_call(entry, "getKey", OBJECT, linker)?),
    ]);
    linker.checked_cast(string, 10, code);
    code.push(W::LocalSet(10));
    nonnull(10, linker, code);
    code.push(W::LocalGet(7));
    attribute_key(10, linker, code)?;
    code.extend([
        W::LocalGet(9),
        W::Call(virtual_call(entry, "getValue", OBJECT, linker)?),
    ]);
    linker.checked_cast(string, 10, code);
    code.extend([
        W::Call(virtual_call(MAP, "put", PUT, linker)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn attribute_key<R: Read + Seek>(
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(text));
    change_case(text, false, linker, code)?;
    code.push(W::StructNew(linker.builtin_instance(ATTRIBUTE)));
    Ok(())
}

pub(in crate::wasm::bytecode) fn change_case<R: Read + Seek>(
    text: u32,
    upper: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let english = linker.object_constant(Builtin::Collections(Collection::Locale), "ENGLISH");
    code.extend([
        W::LocalGet(text),
        W::Call(linker.initialize(english.owner)),
        W::GlobalGet(english.index),
        W::Call(virtual_call(
            Builtin::String,
            if upper { "toUpperCase" } else { "toLowerCase" },
            "(Ljava/util/Locale;)Ljava/lang/String;",
            linker,
        )?),
    ]);
    Ok(())
}

fn describe<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, PROVIDER, 0, code);
    code.extend([
        W::Call(virtual_call(
            Class::Provider.builtin(),
            "getName",
            STRING,
            linker,
        )?),
        W::Call(word(": ", linker)),
    ]);
    field(class, TYPE, 0, code);
    code.push(W::Call(word(".", linker)));
    field(class, ALGORITHM, 0, code);
    code.push(W::Call(word(" -> ", linker)));
    field(class, IMPLEMENTATION, 0, code);
    for (slot, owner, label) in [
        (ALIASES, LIST, "\r\n  aliases: "),
        (ATTRIBUTES, MAP, "\r\n  attributes: "),
    ] {
        field(class, slot, 0, code);
        code.extend([
            W::LocalTee(1),
            W::Call(virtual_call(owner, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("", linker)),
            W::Else,
            W::Call(word(label, linker)),
        ]);
        object_string(1, linker, code)?;
        code.extend([W::Call(linker.concatenate_strings(2)), W::End]);
    }
    code.extend([
        W::Call(word("\r\n", linker)),
        W::Call(linker.concatenate_strings(10)),
    ]);
    Ok(vec![PAYLOAD])
}

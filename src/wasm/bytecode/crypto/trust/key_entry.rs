//! Java keystore entry wrappers and protection checks.

mod access;
mod attributes;
mod values;

use super::*;
use crate::wasm::bytecode::{
    arrays::Helper as ArrayHelper,
    collections::{self, Class as Collection},
    documents::virtual_call,
    instant::static_call,
    link::NULL_REF,
};

const STORE: Builtin = Builtin::Crypto(KeyStore);
const TRUSTED: Builtin = Builtin::Crypto(TrustedCertificateEntry);
const PRIVATE: Builtin = Builtin::Crypto(PrivateKeyEntry);
const PASSWORD: Builtin = Builtin::Crypto(PasswordProtection);
const SET: &str = "()Ljava/util/Set;";
const CERT: &str = "()Ljava/security/cert/Certificate;";
const CHAIN: &str = "()[Ljava/security/cert/Certificate;";
const KEY: &str = "()Ljava/security/PrivateKey;";
const LOAD_KEY: &str = "(Ljava/security/PrivateKey;[Ljava/security/cert/Certificate;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Method {
    Init { private: bool, attributes: bool },
    Attributes,
    StoreAttributes,
    Read(u32),
    CloneChain,
    Leaf,
    Get,
    Set,
    Is,
    Attribute,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::crypto) fn] class, name, descriptor => Self;
        (KeyStore, "getEntry", "(Ljava/lang/String;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Entry;") => Self::Get,
        (KeyStore, "setEntry", "(Ljava/lang/String;Ljava/security/KeyStore$Entry;Ljava/security/KeyStore$ProtectionParameter;)V") => Self::Set,
        (KeyStore, "entryInstanceOf", "(Ljava/lang/String;Ljava/lang/Class;)Z") => Self::Is,
        (KeyStore, "getAttributes", "(Ljava/lang/String;)Ljava/util/Set;") => Self::StoreAttributes,
        (KeyStoreEntry, "getAttributes", SET) => Self::Attributes,
        (KeyStoreEntryAttribute, "getName" | "getValue", STRING) => Self::Attribute,
        (TrustedCertificateEntry, "<init>", "(Ljava/security/cert/Certificate;)V") => Self::Init { private: false, attributes: false },
        (TrustedCertificateEntry, "<init>", "(Ljava/security/cert/Certificate;Ljava/util/Set;)V") => Self::Init { private: false, attributes: true },
        (TrustedCertificateEntry, "getTrustedCertificate", CERT) => Self::Read(0),
        (TrustedCertificateEntry, "getAttributes", SET) => Self::Read(1),
        (PrivateKeyEntry, "<init>", LOAD_KEY) => Self::Init { private: true, attributes: false },
        (PrivateKeyEntry, "<init>", "(Ljava/security/PrivateKey;[Ljava/security/cert/Certificate;Ljava/util/Set;)V") => Self::Init { private: true, attributes: true },
        (PrivateKeyEntry, "getPrivateKey", KEY) => Self::Read(0),
        (PrivateKeyEntry, "getCertificate", CERT) => Self::Leaf,
        (PrivateKeyEntry, "getCertificateChain", CHAIN) => Self::CloneChain,
        (PrivateKeyEntry, "getAttributes", SET) => Self::Read(2),
    }

    pub(in crate::wasm::bytecode::crypto) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Get | Self::Set | Self::Is | Self::StoreAttributes => FINAL,
                Self::Attribute => ABSTRACT,
                _ => 0,
            }
    }

    pub(in crate::wasm::bytecode::crypto) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init {
                private,
                attributes,
            } => return values::initialize(class, private, attributes, linker, code),
            Self::Get => return access::get(class, linker, code),
            Self::Set => return access::set(class, linker, code),
            Self::Is => return access::is(class, linker, code),
            Self::StoreAttributes => {
                check_store(class, linker, code);
                nonnull(1, linker, code);
                attributes::load(class, 2, linker, code)?;
                return Ok(attributes::LOCALS.to_vec());
            }
            Self::Attributes => values::empty_set(class, linker, code)?,
            Self::Read(slot) => field(class, slot, 0, code),
            Self::CloneChain => {
                field(class, 1, 0, code);
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
            }
            Self::Leaf => {
                linker.classes.load("[Ljava/security/cert/Certificate;")?;
                let array = linker.classes.reference_array().unwrap();
                field(class, 1, 0, code);
                code.extend([cast(array), W::I32Const(0), W::ArrayGet(array)]);
            }
            Self::Attribute => code.push(W::Unreachable),
        }
        Ok(Vec::new())
    }
}

fn fail<R: Read + Seek>(
    builtin: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    super::super::cert_path::fail(builtin, message, linker, code);
}

fn non_null<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        Builtin::NullPointerException,
        "invalid null input",
        linker,
        code,
    );
    code.push(W::End);
}

fn reject<R: Read + Seek>(
    builtin: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    fail(builtin, message, linker, code);
    code.push(W::End);
}

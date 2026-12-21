//! Java keystore entry wrappers and protection checks.

mod access;
mod attributes;
mod file;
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
    Callback,
    Describe(Class),
    BuilderInit,
    BuilderAbstract,
    BuilderNew,
    BuilderGet(bool),
    FileOpen(bool),
    FileBuilder(bool),
    FileGet(bool),
    StoreParameter,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::crypto) fn] class, name, descriptor => Self;
        (KeyStore, "store", "(Ljava/security/KeyStore$LoadStoreParameter;)V") => Self::StoreParameter,
        (SecretKeyEntry, "<init>", "(Ljavax/crypto/SecretKey;)V") => Self::Init {private:false,attributes:false},
        (SecretKeyEntry, "<init>", "(Ljavax/crypto/SecretKey;Ljava/util/Set;)V") => Self::Init {private:false,attributes:true},
        (SecretKeyEntry, "getSecretKey", "()Ljavax/crypto/SecretKey;") => Self::Read(0),
        (SecretKeyEntry, "getAttributes", SET) => Self::Read(1),
        (SecretKeyEntry | TrustedCertificateEntry | PrivateKeyEntry, "toString", STRING) => Self::Describe(class),
        (CallbackProtection, "<init>", "(Ljavax/security/auth/callback/CallbackHandler;)V") => Self::Callback,
        (CallbackProtection, "getCallbackHandler", "()Ljavax/security/auth/callback/CallbackHandler;") => Self::Read(0),
        (KeyStore, "getInstance", "(Ljava/io/File;[C)Ljava/security/KeyStore;") => Self::FileOpen(false),
        (KeyStore, "getInstance", "(Ljava/io/File;Ljava/security/KeyStore$LoadStoreParameter;)Ljava/security/KeyStore;") => Self::FileOpen(true),
        (KeyStoreBuilder, "newInstance", "(Ljava/io/File;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Builder;") => Self::FileBuilder(false),
        (KeyStoreBuilder, "newInstance", "(Ljava/lang/String;Ljava/security/Provider;Ljava/io/File;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Builder;") => Self::FileBuilder(true),
        (FileStoreBuilder, "getKeyStore", "()Ljava/security/KeyStore;") => Self::FileGet(false),
        (FileStoreBuilder, "getProtectionParameter", "(Ljava/lang/String;)Ljava/security/KeyStore$ProtectionParameter;") => Self::FileGet(true),
        (KeyStoreBuilder, "<init>", "()V") => Self::BuilderInit,
        (KeyStoreBuilder, "newInstance", "(Ljava/security/KeyStore;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Builder;") => Self::BuilderNew,
        (KeyStoreBuilder, "getKeyStore", "()Ljava/security/KeyStore;") => Self::BuilderAbstract,
        (KeyStoreBuilder, "getProtectionParameter", "(Ljava/lang/String;)Ljava/security/KeyStore$ProtectionParameter;") => Self::BuilderAbstract,
        (LoadedStoreBuilder, "getKeyStore", "()Ljava/security/KeyStore;") => Self::BuilderGet(false),
        (LoadedStoreBuilder, "getProtectionParameter", "(Ljava/lang/String;)Ljava/security/KeyStore$ProtectionParameter;") => Self::BuilderGet(true),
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
        if matches!(self, Self::BuilderInit) {
            return PROTECTED;
        }
        PUBLIC
            | match self {
                Self::BuilderNew | Self::FileBuilder(_) => STATIC,
                Self::FileOpen(_) => STATIC | FINAL,
                Self::FileGet(_) => crate::java::classfile::SYNCHRONIZED,
                Self::BuilderAbstract => ABSTRACT,
                Self::StoreParameter => FINAL,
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
            Self::StoreParameter => {
                check_store(class, linker, code);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
            }
            Self::FileOpen(parameter) => return file::open(class,parameter,linker,code),
            Self::FileBuilder(typed) => return file::builder(typed,linker,code),
            Self::FileGet(protection) => return file::get(class,protection,linker,code),
            Self::BuilderInit => {}
            Self::BuilderAbstract => code.push(W::Unreachable),
            Self::BuilderNew => {
                nonnull(0, linker, code);
                nonnull(1, linker, code);
                native(linker.classes.load_builtin(STORE), code);
                code.extend([
                    W::Call(linker.import(Import::KeyStoreSize)),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                reject(
                    Builtin::IllegalArgumentException,
                    "KeyStore not initialized",
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::StructNew(instance(LoadedStoreBuilder, linker)),
                ]);
            }
            Self::BuilderGet(false) => {
                set_field(class, 2, [W::I32Const(1)], code);
                field(class, 0, 0, code);
            }
            Self::BuilderGet(true) => {
                nonnull(1, linker, code);
                field(class, 2, 0, code);
                code.push(W::I32Eqz);
                reject(
                    Builtin::IllegalStateException,
                    "getKeyStore() must be called first",
                    linker,
                    code,
                );
                field(class, 1, 0, code);
            }
            Self::Callback => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::NullPointerException,
                    "handler must not be null",
                    linker,
                    code,
                );
                set_field(class, 0, [W::LocalGet(1)], code);
            }
            Self::Describe(kind) => return values::describe(class, kind, linker, code),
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

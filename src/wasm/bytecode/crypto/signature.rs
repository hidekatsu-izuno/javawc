//! Java Signature methods and their OpenSSL archive ABI.

mod keys;
pub(super) mod parameters;
mod signed;
mod spi;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, crypto::signature as sig},
};

use super::{
    Builtin, Class, Class::*, EXTERN, Layout, Linker, PAYLOAD, array_length, cast, fail_if, field,
    instance, literal, native, nonnull, nonnull_with, set_field, verify_range, virtual_call,
};
use crate::wasm::bytecode::{instant::static_call, security_domain::Class as Security};
use crate::wasm::bytecode::{
    nio::{LIMIT, POSITION},
    standard,
};

const NULL: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const ARGUMENT: Builtin = Builtin::IllegalArgumentException;
const INVALID_KEY: Builtin = Builtin::Crypto(InvalidKey);
const SIGNATURE_ERROR: Builtin = Builtin::Crypto(SignatureException);
const PROVIDER_ERROR: Builtin = Builtin::Crypto(ProviderException);

#[derive(Clone, Copy)]
pub(super) enum Input {
    Byte,
    Array,
    Range,
    Buffer,
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Signed(signed::Method),
    Open(u8),
    Provider,
    Clone,
    Text,
    Legacy(bool),
    Spi(spi::Method),
    GetParameters,
    Algorithm,
    SetParameters,
    Parameters(parameters::Op),
    Init {
        direction: i32,
        certificate: bool,
        random: bool,
    },
    Update(Input),
    Sign(bool),
    Verify(bool),
    CertificateKey(bool),
    Keys(keys::Op),
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (Signature, "getInstance", "(Ljava/lang/String;)Ljava/security/Signature;") => Self::Open(0),
        (Signature, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Signature;") => Self::Open(1),
        (Signature, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/Signature;") => Self::Open(2),
        (SignedObject, "<init>", "(Ljava/io/Serializable;Ljava/security/PrivateKey;Ljava/security/Signature;)V") => Self::Signed(signed::Method::Init),
        (SignedObject, "getObject", "()Ljava/lang/Object;") => Self::Signed(signed::Method::Object),
        (SignedObject, "getSignature", "()[B") => Self::Signed(signed::Method::Bytes),
        (SignedObject, "getAlgorithm", "()Ljava/lang/String;") => Self::Signed(signed::Method::Algorithm),
        (SignedObject, "verify", "(Ljava/security/PublicKey;Ljava/security/Signature;)Z") => Self::Signed(signed::Method::Verify),
        (Signature, "getProvider", "()Ljava/security/Provider;") => Self::Provider,
        (Signature, "getParameters", "()Ljava/security/AlgorithmParameters;") => Self::GetParameters,
        (Signature, "getParameter", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Legacy(name == "setParameter"),
        (Signature, "setParameter", "(Ljava/lang/String;Ljava/lang/Object;)V") => Self::Legacy(name == "setParameter"),
        (Signature | SignatureSpi, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Signature, "toString", "()Ljava/lang/String;") => Self::Text,
        (Signature, "getAlgorithm", "()Ljava/lang/String;") => Self::Algorithm,
        (Signature, "setParameter", "(Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::SetParameters,
        (Signature, "initSign", "(Ljava/security/PrivateKey;)V") => Self::Init { direction: sig::SIGN, certificate: false, random: false },
        (Signature, "initSign", "(Ljava/security/PrivateKey;Ljava/security/SecureRandom;)V") => Self::Init { direction: sig::SIGN, certificate: false, random: true },
        (Signature, "initVerify", "(Ljava/security/PublicKey;)V") => Self::Init { direction: sig::VERIFY, certificate: false, random: false },
        (Signature, "initVerify", "(Ljava/security/cert/Certificate;)V") => Self::Init { direction: sig::VERIFY, certificate: true, random: false },
        (Signature, "update", "(B)V") => Self::Update(Input::Byte),
        (Signature, "update", "([B)V") => Self::Update(Input::Array),
        (Signature, "update", "([BII)V") => Self::Update(Input::Range),
        (Signature, "update", "(Ljava/nio/ByteBuffer;)V") => Self::Update(Input::Buffer),
        (Signature, "sign", "()[B") => Self::Sign(false),
        (Signature, "sign", "([BII)I") => Self::Sign(true),
        (Signature, "verify", "([B)Z") => Self::Verify(false),
        (Signature, "verify", "([BII)Z") => Self::Verify(true),
        (Certificate, "getPublicKey", "()Ljava/security/PublicKey;") => Self::CertificateKey(false),
        (CertificateImpl, "getPublicKey", "()Ljava/security/PublicKey;") => Self::CertificateKey(true),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| spi::Method::operation(class, name, descriptor).map(Self::Spi))
            .or_else(|| keys::Op::find(class, name, descriptor).map(Self::Keys))
            .or_else(|| parameters::Op::find(class, name, descriptor).map(Self::Parameters))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(spi::Method::operation_signatures(class))
            .chain(keys::Op::operation_signatures(class))
            .chain(parameters::Op::operation_signatures(class))
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Open(_) => PUBLIC | STATIC,
            Self::Signed(_) | Self::Clone | Self::Text => PUBLIC,
            Self::CertificateKey(true) => PUBLIC,
            Self::CertificateKey(false) => PUBLIC | ABSTRACT,
            Self::Keys(op) => op.flags(),
            Self::Spi(op) => op.flags(),
            Self::Parameters(_) | Self::SetParameters => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if owner == Signature {
            spi::dispatch(self, class, linker, code)?;
        }
        match self {
            Self::Spi(op) => op.emit(class, linker, code),
            Self::Signed(method) => method.emit(class, linker, code),
            Self::Clone => {
                code.extend([W::LocalGet(0), W::Call(linker.object_clone())]);
                Ok(vec![])
            }
            Self::Legacy(_) => {
                super::throw(Builtin::Crypto(InvalidParameter), linker, code);
                Ok(vec![])
            }
            Self::GetParameters => {
                field(class, 3, 0, code);
                Ok(vec![])
            }
            Self::Text => {
                code.push(literal("Signature object: ", linker));
                field(class, 2, 0, code);
                field(class, 4, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::I32Const(spi::SIGN),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    literal("<initialized for signing>", linker),
                    W::Else,
                    literal("<initialized for verifying>", linker),
                    W::End,
                    W::Else,
                    literal("<not initialized>", linker),
                    W::End,
                    W::Call(linker.concatenate_strings(3)),
                ]);
                Ok(vec![ValType::I32])
            }
            Self::Provider => {
                field(class, 5, 0, code);
                Ok(vec![])
            }
            Self::Open(mode) => open(class, mode, linker, code),
            Self::Algorithm => {
                field(class, 2, 0, code);
                Ok(vec![])
            }
            Self::Init {
                direction,
                certificate,
                random,
            } => initialize(class, direction, certificate, random, linker, code),
            Self::Update(input) => update(class, input, linker, code),
            Self::Sign(range) => finish(class, sig::SIGN, range, linker, code),
            Self::Verify(range) => finish(class, sig::VERIFY, range, linker, code),
            Self::CertificateKey(loaded) => {
                if loaded {
                    native(class, code);
                    code.extend([
                        W::Call(linker.import(Import::CertificatePublicKey)),
                        W::LocalSet(1),
                    ]);
                    nullable_key(1, PublicKeyImpl, linker, code);
                    Ok(vec![EXTERN])
                } else {
                    code.push(W::Unreachable);
                    Ok(vec![])
                }
            }
            Self::Keys(op) => op.emit(class, owner, linker, code),
            Self::SetParameters => {
                let locals = parameters::set(class, linker, code)?;
                set_field(
                    class,
                    3,
                    [
                        literal("RSASSA-PSS", linker),
                        W::I32Const(
                            crate::wasm::archive_runtime::crypto::cipher::PARAM_SIGNATURE_PSS,
                        ),
                        W::LocalGet(1),
                        W::I32Const(0),
                        NULL,
                        NULL,
                        W::StructNew(instance(AlgorithmParameters, linker)),
                    ],
                    code,
                );
                Ok(locals)
            }
            Self::Parameters(op) => op.emit(class, linker, code),
        }
    }
}

// Resolve a name through the guest registry once. A supplied provider object
// can remain usable after removal, but a matching name alone grants no SPI.
fn open<R: Read + Seek>(
    class: u32,
    mode: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let selected = if mode == 0 { 1 } else { 2 };
    let handle = selected + 2;
    let id = handle + 1;
    if mode != 0 {
        nonnull(0, linker, code);
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?;
        super::factory::resolve_provider(
            class,
            mode,
            [1, selected, selected + 1],
            concat,
            linker,
            code,
        )?;
    }
    open_arguments(false, linker, code)?;
    code.extend([Call(linker.import(Import::SignatureOpen)), LocalSet(handle)]);
    open_status(id, linker, code);
    code.extend([
        LocalGet(handle),
        RefAsNonNull,
        Call(linker.import(Import::SignatureProvider)),
        LocalSet(id),
    ]);
    select_builtin(class, mode, selected, id, false, linker, code)?;
    // A digest-based signature needs the native digest provider as well.
    // PSS parameters are supplied later and EdDSA has no such dependency.
    code.extend([
        LocalGet(handle),
        RefAsNonNull,
        Call(linker.import(Import::SignatureNeedsDigest)),
        If(BlockType::Empty),
        literal("SUN", linker),
        Call(static_call(
            class,
            Builtin::SecurityDomain(Security::Security),
            "getProvider",
            "(Ljava/lang/String;)Ljava/security/Provider;",
            linker,
        )?),
        RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::SecurityDomain(Security::SunProvider)),
        )),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
    code.push(End);
    code.extend([
        LocalGet(handle),
        NULL,
        LocalGet(0),
        NULL,
        I32Const(0),
        LocalGet(selected),
        StructNew(instance(SignatureImpl, linker)),
    ]);
    let mut locals = vec![PAYLOAD, PAYLOAD, EXTERN, ValType::I32];
    if mode == 0 && linker.classes.target_release() <= 11 {
        locals.push(ValType::I32);
    }
    Ok(locals)
}

// Java 8 and 11 also expose RSA services through the legacy JSSE provider.
// Select in registration order, retaining the actual provider object.
fn legacy_rsa<R: Read + Seek>(
    class: u32,
    mode: u8,
    selected: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    let rsa = linker.classes.load_builtin(Builtin::SecurityDomain(Security::SunRsaSign));
    let jsse = linker.classes.load_builtin(Builtin::SecurityDomain(Security::LegacySunJsse));
    let providers = selected + 1;
    if mode == 0 {
        let storage = linker.classes.load("[Ljava/security/Provider;")?;
        code.extend([
            Call(static_call(class, Builtin::SecurityDomain(Security::Security),
                "getProviders", "()[Ljava/security/Provider;", linker)?),
            LocalSet(providers),
            I32Const(0),
            LocalSet(index),
            Loop(BlockType::Empty),
            LocalGet(index),
            LocalGet(providers),
            cast(storage),
            ArrayLen,
            I32GeU,
        ]);
        fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
        code.extend([
            LocalGet(providers),
            cast(storage),
            LocalGet(index),
            ArrayGet(storage),
            LocalSet(selected),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
        ]);
    }
    code.extend([
        LocalGet(selected),
        RefTestNonNull(HeapType::Concrete(rsa)),
        LocalGet(selected),
        RefTestNonNull(HeapType::Concrete(jsse)),
        I32Or,
        I32Eqz,
    ]);
    if mode == 0 {
        // The key factory also uses this local for its optional custom SPI.
        code.extend([BrIf(0), End, NULL, LocalSet(providers)]);
    } else {
        fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
    }
    Ok(())
}

// SignatureProvider returns a provider ID. AsymmetricOpen returns a key
// algorithm ID instead, with RSA and RSA-PSS occupying the first two slots.
fn select_builtin<R: Read + Seek>(
    class: u32,
    mode: u8,
    selected: u32,
    id: u32,
    key: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    code.extend([
        LocalGet(id),
        I32Const(1),
        if key { I32LeU } else { I32Eq },
        If(BlockType::Empty),
    ]);
    let release = linker.classes.target_release();
    if release <= 11 {
        if !key {
            code.extend([
                LocalGet(id - 1),
                RefAsNonNull,
                I32Const(i32::from(release)),
                Call(linker.import(Import::SignatureLegacyJsse)),
                If(BlockType::Empty),
            ]);
        }
        legacy_rsa(class, mode, selected, id + 1, linker, code)?;
        if !key {
            code.push(Else);
        }
    }
    let mut select = |name: &str, kind: Security, code: &mut Vec<W<'static>>| -> Result<()> {
        if mode == 0 {
            code.extend([
                literal(name, linker),
                Call(static_call(
                    class,
                    Builtin::SecurityDomain(Security::Security),
                    "getProvider",
                    "(Ljava/lang/String;)Ljava/security/Provider;",
                    linker,
                )?),
                LocalSet(selected),
            ]);
        }
        let expected = linker.classes.load_builtin(Builtin::SecurityDomain(kind));
        code.extend([
            LocalGet(selected),
            RefTestNonNull(HeapType::Concrete(expected)),
            I32Eqz,
        ]);
        fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
        Ok(())
    };
    if release > 11 || !key {
        select("SunRsaSign", Security::SunRsaSign, code)?;
    }
    if release <= 11 && !key {
        code.push(End);
    }
    code.extend([
        Else,
        LocalGet(id),
        I32Const(if key { sig::DSA } else { 0 }),
        I32Eq,
        If(BlockType::Empty),
    ]);
    select("SUN", Security::SunProvider, code)?;
    code.push(Else);
    if key {
        code.extend([LocalGet(id), I32Const(sig::DH), I32Eq, If(BlockType::Empty)]);
        select("SunJCE", Security::SunJce, code)?;
        code.push(Else);
    }
    select("SunEC", Security::SunEc, code)?;
    if key {
        code.push(End);
    }
    code.extend([End, End]);
    Ok(())
}

fn chars<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(local, string, chars));
    Ok(())
}

pub(super) fn open_arguments<R: Read + Seek>(
    provider: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(0, linker, code);
    if provider {
        nonnull_with(1, ARGUMENT, linker, code);
        chars(1, linker, code)?;
        code.extend([W::ArrayLen, W::I32Eqz]);
        fail_if(ARGUMENT, linker, code);
    }
    chars(0, linker, code)?;
    if provider {
        chars(1, linker, code)?;
    } else {
        code.push(NULL);
    }
    code.push(W::I32Const(i32::from(linker.classes.target_release())));
    Ok(())
}

pub(super) fn open_status<R: Read + Seek>(
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalTee(status), W::I32Const(sig::NO_PROVIDER), W::I32Eq]);
    fail_if(Builtin::Crypto(NoProvider), linker, code);
    code.push(W::LocalGet(status));
    fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
}

fn nullable_key<R: Read + Seek>(
    handle: u32,
    class: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(handle),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
    ]);
    wrap_key(handle, class == PrivateKeyImpl, linker, code);
    code.push(W::End);
}

fn initialize<R: Read + Seek>(
    class: u32,
    direction: i32,
    certificate: bool,
    random: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = if random { 3 } else { 2 };
    let handle = key + 1;
    let bytes = key + 2;
    if certificate {
        nonnull(1, linker, code);
        let implementation = instance(CertificateImpl, linker);
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(implementation)),
            W::If(BlockType::Empty),
        ]);
        field(implementation, 0, 1, code);
        code.extend([
            W::RefAsNonNull,
            W::Call(linker.import(Import::CertificateCanVerify)),
            W::I32Eqz,
        ]);
        fail_if(INVALID_KEY, linker, code);
        code.extend([
            W::End,
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Crypto(Certificate),
                "getPublicKey",
                "()Ljava/security/PublicKey;",
                linker,
            )?),
        ]);
    } else {
        code.push(W::LocalGet(1));
    }
    code.push(W::LocalSet(key));
    spi::initialize(class, direction, random, key, linker, code)?;
    nonnull_with(key, INVALID_KEY, linker, code);
    let implementation = instance(
        if direction == sig::SIGN {
            PrivateKeyImpl
        } else {
            PublicKeyImpl
        },
        linker,
    );
    code.extend([
        W::LocalGet(key),
        W::RefTestNonNull(HeapType::Concrete(implementation)),
        W::If(BlockType::Empty),
    ]);
    field(implementation, 0, key, code);
    code.extend([
        W::LocalSet(handle),
        W::Else,
        W::LocalGet(key),
        W::Call(virtual_call(
            Builtin::Crypto(Key),
            "getEncoded",
            "()[B",
            linker,
        )?),
        W::LocalSet(bytes),
        W::End,
    ]);
    native(class, code);
    code.extend([
        W::I32Const(direction),
        W::LocalGet(handle),
        W::LocalGet(bytes),
        W::RefCastNullable(HeapType::Concrete(linker.classes.load("[B")?)),
        W::Call(linker.import(Import::SignatureInit)),
    ]);
    fail_if(INVALID_KEY, linker, code);
    spi::set_state(class, direction, code);
    Ok(vec![PAYLOAD, EXTERN, PAYLOAD])
}

fn ready<R: Read + Seek>(
    class: u32,
    direction: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, 4, 0, code);
    if direction == 0 {
        code.push(W::I32Eqz);
    } else {
        code.extend([W::I32Const(spi::state(direction)), W::I32Ne]);
    }
    fail_if(SIGNATURE_ERROR, linker, code);
}

fn update<R: Read + Seek>(
    class: u32,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(input, Input::Array) {
        nonnull(1, linker, code);
    }
    ready(class, 0, linker, code);
    let bytes = linker.classes.load("[B")?;
    match input {
        Input::Range => {
            nonnull_with(1, ARGUMENT, linker, code);
            verify_range(bytes, 2, 3, ARGUMENT, linker, code);
        }
        Input::Buffer => nonnull(1, linker, code),
        _ => (),
    }
    spi::update(class, input, bytes, linker, code)?;
    native(class, code);
    match input {
        Input::Byte => code.extend([NULL, W::LocalGet(1), W::I32Const(0)]),
        Input::Array => {
            code.extend([W::LocalGet(1), cast(bytes), W::I32Const(0)]);
            array_length(1, bytes, code);
        }
        Input::Range => code.extend([W::LocalGet(1), cast(bytes), W::LocalGet(2), W::LocalGet(3)]),
        Input::Buffer => {
            let layout = Layout::load(linker)?;
            layout.positioned_contents(1, code);
            layout.remaining(1, code);
        }
    }
    code.push(W::Call(linker.import(Import::SignatureUpdate)));
    fail_if(SIGNATURE_ERROR, linker, code);
    if matches!(input, Input::Buffer) {
        let layout = Layout::load(linker)?;
        layout.set(1, POSITION, code, |code| layout.get(1, LIMIT, code));
    }
    Ok(vec![])
}

fn finish<R: Read + Seek>(
    class: u32,
    direction: i32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let verifying = direction == sig::VERIFY;
    let first = if range {
        4
    } else if verifying {
        2
    } else {
        1
    };
    let count = first + 1;
    let bytes = linker.classes.load("[B")?;
    if range && !verifying {
        nonnull_with(1, ARGUMENT, linker, code);
        verify_range(bytes, 2, 3, ARGUMENT, linker, code);
    }
    ready(class, direction, linker, code);
    if verifying {
        if range {
            nonnull_with(1, ARGUMENT, linker, code);
            verify_range(bytes, 2, 3, ARGUMENT, linker, code);
        } else {
            nonnull(1, linker, code);
        }
    }
    spi::finish(class, verifying, range, linker, code)?;
    native(class, code);
    code.push(W::I32Const(direction));
    if range {
        code.extend([W::LocalGet(1), cast(bytes), W::LocalGet(2), W::LocalGet(3)]);
    } else if verifying {
        code.extend([W::LocalGet(1), cast(bytes), W::I32Const(0)]);
        array_length(1, bytes, code);
    } else {
        code.extend([NULL, W::I32Const(0), W::I32Const(0)]);
    }
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::Call(linker.import(Import::SignatureFinish)),
        W::LocalSet(first),
        W::LocalSet(count),
    ]);
    fail_if(SIGNATURE_ERROR, linker, code);
    code.push(W::LocalGet(if verifying || range { count } else { first }));
    Ok(vec![PAYLOAD, ValType::I32])
}

// Choose the Java interfaces from the decoded OpenSSL key, including when
// the key came from a certificate, a key store, or an algorithm alias.
pub(super) fn wrap_key<R: Read + Seek>(
    handle: u32,
    private: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let cases = if private {
        [
            RsaPrivateImpl,
            EcPrivateImpl,
            DsaPrivateImpl,
            EdEcPrivateImpl,
            XecPrivateImpl,
            DhPrivateImpl,
            RsaSimplePrivateImpl,
        ]
    } else {
        [
            RsaPublicImpl,
            EcPublicImpl,
            DsaPublicImpl,
            EdEcPublicImpl,
            XecPublicImpl,
            DhPublicImpl,
            RsaPublicImpl,
        ]
    };
    let fallback = if private {
        PrivateKeyImpl
    } else {
        PublicKeyImpl
    };
    let default = cases.len() as u32;
    // SecurityKeyKind uses the runtime's Algorithm ordinal. Branch once so
    // each wrapping operation queries the native key exactly once.
    c.push(W::Block(BlockType::Result(PAYLOAD)));
    for _ in 0..=default {
        c.push(W::Block(BlockType::Empty));
    }
    c.extend([
        W::LocalGet(handle),
        W::RefAsNonNull,
        W::I32Const(private as i32),
        W::Call(l.import(Import::SecurityKeyKind)),
        W::BrTable(vec![0, 0, 1, 2, 3, 3, 3, 4, 4, 4, 5, 6].into(), default),
    ]);
    for (i, kind) in cases.into_iter().enumerate() {
        let available = match i {
            3 => l.classes.target_release() >= 15,
            4 => l.classes.target_release() >= 11,
            _ => true,
        };
        c.extend([
            W::End,
            W::LocalGet(handle),
            W::StructNew(instance(if available { kind } else { fallback }, l)),
            W::Br(default - i as u32),
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(handle),
        W::StructNew(instance(fallback, l)),
        W::End,
    ]);
}

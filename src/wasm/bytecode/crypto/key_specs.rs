//! Diffie-Hellman and password-based key interfaces and value objects.
use super::*;
use crate::{
    java::classfile::{BRIDGE, SYNTHETIC},
    wasm::bytecode::exceptions,
};

const PARAMS: &str = "()Ljavax/crypto/spec/DHParameterSpec;";
const BIG: &str = "()Ljava/math/BigInteger;";
const NIL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const INVALID: Builtin = Builtin::Crypto(InvalidKeySpec);

#[derive(Clone, Copy)]
pub(super) enum Op {
    Abstract,
    DefaultParams,
    Bridge,
    Params,
    Component,
    Init(u32),
    Get(u32),
    Array(u32),
    Clear,
    Password(u32),
    Salt(bool),
    Open(bool),
    Generate,
    Translate,
    Destroy,
    DesInit(bool),
    DesTest(i32),
    Raw,
    Spec,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AsymmetricKey, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::DefaultParams,
        (DhKey, "getParams", PARAMS) => Self::Abstract,
        (DhPublicKey | DhPrivateKey, "getParams", PARAMS) => Self::DefaultParams,
        (DhPublicKey | DhPrivateKey, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Bridge,
        (DhPrivateKey, "getX", BIG) => Self::Abstract,
        (DhPublicKey, "getY", BIG) => Self::Abstract,
        (DhPrivateImpl, "getX", BIG) => Self::Component,
        (DhPublicImpl, "getY", BIG) => Self::Component,
        (DhPublicImpl | DhPrivateImpl, "getParams", PARAMS) => Self::Params,
        (DhGenParameters, "<init>", "(II)V") => Self::Init(2),
        (DhGenParameters, "getPrimeSize", "()I") => Self::Get(0),
        (DhGenParameters, "getExponentSize", "()I") => Self::Get(1),
        (DhParameters, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(2),
        (DhParameters, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;I)V") => Self::Init(3),
        (DhParameters, "getP", BIG) => Self::Get(0),
        (DhParameters, "getG", BIG) => Self::Get(1),
        (DhParameters, "getL", "()I") => Self::Get(2),
        (DhPrivateSpec | DhPublicSpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(3),
        (DhPrivateSpec, "getX", BIG) => Self::Get(0),
        (DhPublicSpec, "getY", BIG) => Self::Get(0),
        (DhPrivateSpec | DhPublicSpec, "getP", BIG) => Self::Get(1),
        (DhPrivateSpec | DhPublicSpec, "getG", BIG) => Self::Get(2),
        (PbeKey, "getPassword", "()[C") => Self::Abstract,
        (PbeKey, "getSalt", "()[B") => Self::Abstract,
        (PbeKey, "getIterationCount", "()I") => Self::Abstract,
        (PbeParameters, "<init>", "([BI)V") => Self::Salt(false),
        (PbeParameters, "<init>", "([BILjava/security/spec/AlgorithmParameterSpec;)V") => Self::Salt(true),
        (PbeParameters, "getSalt", "()[B") => Self::Array(0),
        (PbeParameters, "getIterationCount", "()I") => Self::Get(1),
        (PbeParameters, "getParameterSpec", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(2),
        (DesKeySpec | DesEdeKeySpec, "<init>", "([B)V") => Self::DesInit(false),
        (DesKeySpec | DesEdeKeySpec, "<init>", "([BI)V") => Self::DesInit(true),
        (DesKeySpec | DesEdeKeySpec, "getKey", "()[B") => Self::Array(0),
        (DesKeySpec | DesEdeKeySpec, "isParityAdjusted", "([BI)Z") => Self::DesTest(jca::DES_PARITY),
        (DesKeySpec, "isWeak", "([BI)Z") => Self::DesTest(jca::DES_WEAK),
        (PbeKeySpec, "<init>", "([C)V") => Self::Password(1),
        (PbeKeySpec, "<init>", "([C[BI)V") => Self::Password(3),
        (PbeKeySpec, "<init>", "([C[BII)V") => Self::Password(4),
        (PbeKeySpec, "clearPassword", "()V") => Self::Clear,
        (PbeKeySpec | PbeKeyImpl, "getPassword", "()[C") => Self::Array(0),
        (PbeKeySpec | PbeKeyImpl, "getSalt", "()[B") => Self::Array(1),
        (PbeKeySpec | PbeKeyImpl, "getIterationCount", "()I") => Self::Get(2),
        (PbeKeySpec, "getKeyLength", "()I") => Self::Get(3),
        (PbeKeyImpl, "getEncoded", "()[B") => Self::Array(3),
        (PbeKeyImpl, "getFormat", STRING) => Self::Raw,
        (PbeKeyImpl, "getAlgorithm", STRING) => Self::Get(4),
        (SecretKeyFactory, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;") => Self::Open(false),
        (SecretKeyFactory, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;") => Self::Open(true),
        (SecretKeyFactory, "getAlgorithm", STRING) => Self::Get(0),
        (RawSecretKey, "destroy", "()V") => Self::Destroy,
        (RawSecretKey, "isDestroyed", "()Z") => Self::Get(2),
        (SecretKeyFactory, "translateKey", "(Ljavax/crypto/SecretKey;)Ljavax/crypto/SecretKey;") => Self::Translate,
        (SecretKeyFactory, "generateSecret", "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;") => Self::Generate,
        (SecretKeyFactory, "getKeySpec", "(Ljavax/crypto/SecretKey;Ljava/lang/Class;)Ljava/security/spec/KeySpec;") => Self::Spec,
    }

    pub(super) fn flags(self, class: Class) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bridge => BRIDGE | SYNTHETIC,
                Self::Open(_) | Self::DesTest(_) => STATIC,
                Self::Clear | Self::Generate | Self::Translate | Self::Spec => FINAL,
                Self::Get(_) | Self::Array(_) if matches!(class, PbeKeySpec | SecretKeyFactory) => {
                    FINAL
                }
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::DefaultParams => code.push(NIL),
            Self::Bridge => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Crypto(DhKey),
                    "getParams",
                    PARAMS,
                    linker,
                )?),
            ]),
            Self::Init(n) => {
                for i in 0..n {
                    set_field(class, i, [W::LocalGet(i + 1)], code);
                }
            }
            Self::Get(i) => field(class, i, 0, code),
            Self::Params | Self::Component => {
                let private = owner == DhPrivateImpl;
                if matches!(self, Self::Params) {
                    for i in 0..2 {
                        native(class, code);
                        component(private, i, linker, code);
                    }
                    native(class, code);
                    code.extend([
                        W::I32Const(private as i32),
                        W::Call(linker.import(Import::DhLength)),
                        W::StructNew(instance(DhParameters, linker)),
                    ]);
                } else {
                    native(class, code);
                    component(private, 2, linker, code);
                }
            }
            Self::Raw => code.push(literal("RAW", linker)),
            Self::Open(provider) => {
                let kind = 1 + u32::from(provider);
                signature::open_arguments(provider, linker, code)?;
                code.extend([W::Call(linker.import(Import::PbkdfOpen)), W::LocalSet(kind)]);
                signature::open_status(kind + 1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(kind),
                    W::StructNew(instance(SecretKeyFactory, linker)),
                ]);
                return Ok(vec![ValType::I32; 2]);
            }
            Self::Clear => {
                let chars = linker.classes.load("[C")?;
                field(class, 0, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    cast(chars),
                    W::I32Const(0),
                    W::I32Const(32),
                    W::LocalGet(1),
                    cast(chars),
                    W::ArrayLen,
                    W::ArrayFill(chars),
                ]);
                set_field(class, 0, [NIL], code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Array(i) => {
                let password = i == 0 && matches!(owner, PbeKeySpec | PbeKeyImpl);
                let array = linker.classes.load(if password { "[C" } else { "[B" })?;
                field(class, i, 0, code);
                code.push(W::LocalSet(1));
                if password {
                    code.extend([W::LocalGet(1), W::RefIsNull]);
                    reject(
                        Builtin::IllegalStateException,
                        "password has been cleared",
                        linker,
                        code,
                    );
                }
                clone_array(array, 1, 2, 3, !password, code);
                code.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Salt(nested) => {
                nonnull(1, linker, code);
                let temp = 3 + u32::from(nested);
                clone_array(linker.classes.load("[B")?, 1, temp, temp + 1, false, code);
                set_field(class, 0, [W::LocalGet(temp)], code);
                set_field(class, 1, [W::LocalGet(2)], code);
                if nested {
                    set_field(class, 2, [W::LocalGet(3)], code);
                }
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Password(n) => {
                let chars = linker.classes.load("[C")?;
                let temp = n + 1;
                if n >= 3 {
                    let bytes = linker.classes.load("[B")?;
                    code.extend([W::LocalGet(2), W::RefIsNull]);
                    reject(
                        Builtin::NullPointerException,
                        "the salt parameter must be non-null",
                        linker,
                        code,
                    );
                    code.extend([W::LocalGet(2), cast(bytes), W::ArrayLen, W::I32Eqz]);
                    reject(
                        Builtin::IllegalArgumentException,
                        "the salt parameter must not be empty",
                        linker,
                        code,
                    );
                    for i in 3..=n {
                        code.extend([W::LocalGet(i), W::I32Const(0), W::I32LeS]);
                        reject(
                            Builtin::IllegalArgumentException,
                            if i == 3 {
                                "invalid iterationCount value"
                            } else {
                                "invalid keyLength value"
                            },
                            linker,
                            code,
                        );
                        set_field(class, i - 1, [W::LocalGet(i)], code);
                    }
                    clone_array(bytes, 2, temp, temp + 1, false, code);
                    set_field(class, 1, [W::LocalGet(temp)], code);
                }
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::LocalSet(temp),
                    W::Else,
                ]);
                clone_array(chars, 1, temp, temp + 1, false, code);
                code.push(W::End);
                set_field(class, 0, [W::LocalGet(temp)], code);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::DesTest(_) | Self::DesInit(_) => {
                let (input, offset, operation) = match self {
                    Self::DesTest(op) => (0, Some(1), op),
                    Self::DesInit(offset) => (1, offset.then_some(2), jca::DES_COPY),
                    _ => unreachable!(),
                };
                let bytes = linker.classes.load("[B")?;
                let error = Builtin::Crypto(InvalidKey);
                if input == 0 && owner == DesKeySpec {
                    code.extend([W::LocalGet(input), W::RefIsNull]);
                    reject(error, "null key", linker, code);
                } else {
                    nonnull(input, linker, code);
                }
                let len = if owner == DesKeySpec { 8 } else { 24 };
                let pos = offset.map_or(W::I32Const(0), W::LocalGet);
                code.extend([
                    W::LocalGet(input),
                    cast(bytes),
                    W::ArrayLen,
                    pos.clone(),
                    W::I32Sub,
                    W::I32Const(len),
                    W::I32LtS,
                ]);
                reject(error, "Wrong key size", linker, code);
                code.extend([pos.clone(), W::I32Const(0), W::I32LtS]);
                fail_if(Builtin::ArrayIndexOutOfBoundsException, linker, code);
                code.extend([
                    W::LocalGet(input),
                    cast(bytes),
                    pos,
                    W::I32Const(len),
                    W::I32Const(operation),
                    W::Call(linker.import(Import::DesMaterial)),
                ]);
                let temp = offset.unwrap_or(input) + 1;
                if input == 0 {
                    code.extend([W::LocalSet(temp), W::Drop, W::LocalGet(temp)]);
                    return Ok(vec![ValType::I32]);
                }
                code.extend([W::Drop, W::LocalSet(temp)]);
                set_field(class, 0, [W::LocalGet(temp)], code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Destroy => {
                let bytes = linker.classes.load("[B")?;
                field(class, 0, 0, code);
                code.extend([cast(bytes), W::I32Const(0), W::I32Const(0)]);
                field(class, 0, 0, code);
                code.extend([cast(bytes), W::ArrayLen, W::ArrayFill(bytes)]);
                set_field(class, 2, [W::I32Const(1)], code);
            }
            Self::Generate | Self::Spec | Self::Translate => {
                let translate = matches!(self, Self::Translate);
                let error = if translate {
                    Builtin::Crypto(InvalidKey)
                } else {
                    INVALID
                };
                let generate = matches!(self, Self::Generate);
                let spec = instance(PbeKeySpec, linker);
                let key = instance(PbeKeyImpl, linker);
                let source = if generate { spec } else { key };
                let temp = if generate || translate { 2 } else { 3 };
                des_factory(self, class, temp, linker, code)?;
                let bytes = linker.classes.load("[B")?;
                let chars = linker.classes.load("[C")?;
                if generate {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(spec)),
                        W::I32Eqz,
                    ]);
                    fail_if(INVALID, linker, code);
                    field(spec, 0, 1, code);
                    code.push(W::RefIsNull);
                    reject(
                        Builtin::IllegalStateException,
                        "password has been cleared",
                        linker,
                        code,
                    );
                } else {
                    nonnull_with(1, error, linker, code);
                    if !translate {
                        nonnull_with(2, INVALID, linker, code);
                        code.extend([
                            W::LocalGet(2),
                            W::Call(linker.class_mirror(spec).1),
                            W::Call(virtual_call(
                                Builtin::Class,
                                "isAssignableFrom",
                                "(Ljava/lang/Class;)Z",
                                linker,
                            )?),
                            W::I32Eqz,
                        ]);
                        fail_if(INVALID, linker, code);
                    }
                }
                field(class, 1, 0, code);
                code.extend([
                    W::I32Const(jca::PBE_FACTORY),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                let raw = instance(RawSecretKey, linker);
                let release = W::I32Const(i32::from(linker.classes.target_release()));
                if generate {
                    field(spec, 0, 1, code);
                    code.push(cast(chars));
                } else {
                    for name in ["getAlgorithm", "getFormat"] {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(Builtin::Crypto(Key), name, STRING, linker)?),
                            W::LocalSet(temp),
                        ]);
                        nonnull_with(temp, error, linker, code);
                        code.extend(standard::text(temp, linker.runtime_string(), chars));
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Crypto(Key),
                            "getEncoded",
                            "()[B",
                            linker,
                        )?),
                        W::LocalSet(temp),
                    ]);
                    nonnull_with(temp, error, linker, code);
                    code.extend([
                        W::LocalGet(temp),
                        cast(bytes),
                        W::I32Const(0),
                        W::ArrayNewDefault(chars),
                        release.clone(),
                        W::Call(linker.import(Import::PbeRecover)),
                        W::LocalSet(temp),
                    ]);
                    nonnull_with(temp, error, linker, code);
                    code.push(W::LocalGet(temp));
                    if translate {
                        code.extend([
                            W::LocalGet(1),
                            W::RefTestNonNull(HeapType::Concrete(raw)),
                            W::If(BlockType::Empty),
                            W::LocalGet(1),
                            W::Return,
                            W::End,
                        ]);
                    }
                    if !translate {
                        code.extend([
                            NIL,
                            W::I32Const(0),
                            W::I32Const(0),
                            W::StructNew(spec),
                            W::Return,
                        ]);
                    } else {
                        code.push(cast(chars));
                    }
                }
                if generate || translate {
                    code.extend([
                        W::I32Const(0),
                        W::ArrayNewDefault(bytes),
                        release,
                        W::Call(linker.import(Import::PbePassword)),
                        W::LocalTee(temp),
                        W::RefIsNull,
                    ]);
                    reject(error, "Password is not ASCII", linker, code);
                    code.push(W::LocalGet(temp));
                    canonical_name(class, chars, linker, code);
                    code.extend([W::I32Const(0), W::StructNew(raw), W::Return]);
                }
                code.push(W::End);
                if !generate {
                    if translate {
                        canonical_name(class, chars, linker, code);
                        for method in ["getAlgorithm", "getFormat"] {
                            if method == "getFormat" {
                                code.push(literal("RAW", linker));
                            }
                            code.extend([
                                W::LocalGet(1),
                                W::Call(virtual_call(
                                    Builtin::Crypto(Key),
                                    method,
                                    STRING,
                                    linker,
                                )?),
                                W::Call(virtual_call(
                                    Builtin::String,
                                    "equalsIgnoreCase",
                                    "(Ljava/lang/String;)Z",
                                    linker,
                                )?),
                                W::I32Eqz,
                            ]);
                            fail_if(error, linker, code);
                        }
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(key)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    let interface = linker.classes.load_builtin(Builtin::Crypto(PbeKey));
                    code.push(W::LocalGet(1));
                    linker.type_test(interface, code);
                    code.push(W::I32Eqz);
                    reject(error, "Only PBEKey is accepted", linker, code);
                    if translate {
                        code.push(W::LocalGet(0));
                    }
                    for (name, desc, array) in
                        [("getPassword", "()[C", chars), ("getSalt", "()[B", bytes)]
                    {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(Builtin::Crypto(PbeKey), name, desc, linker)?),
                            W::LocalSet(temp),
                        ]);
                        nonnull_with(temp, error, linker, code);
                        clone_array(array, temp, temp + 1, temp + 2, false, code);
                        code.push(W::LocalGet(temp + 1));
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Crypto(PbeKey),
                            "getIterationCount",
                            "()I",
                            linker,
                        )?),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Crypto(Key),
                            "getEncoded",
                            "()[B",
                            linker,
                        )?),
                        W::LocalSet(temp),
                    ]);
                    nonnull_with(temp, error, linker, code);
                    code.extend([
                        W::LocalGet(temp),
                        cast(bytes),
                        W::ArrayLen,
                        W::I32Const(8),
                        W::I32Mul,
                        W::StructNew(spec),
                    ]);
                    if translate {
                        code.push(W::Call(virtual_call(
                            Builtin::Crypto(SecretKeyFactory),
                            "generateSecret",
                            "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;",
                            linker,
                        )?));
                    }
                    code.extend([W::Return, W::End]);
                }
                if translate {
                    code.push(W::LocalGet(1));
                    return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
                }
                for (i, array) in [(0, chars), (1, bytes)] {
                    field(source, i, 1, code);
                    code.push(W::LocalSet(temp));
                    nonnull_with(temp, INVALID, linker, code);
                    clone_array(array, temp, temp + 1, temp + 2, false, code);
                    code.push(W::LocalGet(temp + 1));
                }
                field(source, 2, 1, code);
                if generate {
                    field(class, 1, 0, code);
                    for (i, array) in [(0, chars), (1, bytes)] {
                        field(source, i, 1, code);
                        code.push(cast(array));
                    }
                    field(source, 2, 1, code);
                    field(source, 3, 1, code);
                    code.extend([
                        W::I32Const(0),
                        W::ArrayNewDefault(bytes),
                        W::Call(linker.import(Import::PbkdfDerive)),
                        W::LocalTee(temp),
                        W::RefIsNull,
                    ]);
                    fail_if(INVALID, linker, code);
                    code.push(W::LocalGet(temp));
                    canonical_name(class, chars, linker, code);
                    code.push(W::StructNew(key));
                } else {
                    field(source, 3, 1, code);
                    code.extend([
                        cast(bytes),
                        W::ArrayLen,
                        W::I32Const(8),
                        W::I32Mul,
                        W::StructNew(spec),
                    ]);
                }
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}
fn reject<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(linker.exception(error), literal(message, linker), code);
    code.push(W::End);
}
pub(super) fn component<R: Read + Seek>(
    private: bool,
    index: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(private as i32),
        W::I32Const(index),
        W::Call(linker.import(Import::DhComponent)),
        W::StructNew(instance(BigInteger, linker)),
    ]);
}

fn canonical_name<R: Read + Seek>(
    class: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, 1, 0, code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::SecretKeyName)),
        W::StructNew(linker.runtime_string()),
    ]);
}

fn des_factory<R: Read + Seek>(
    op: Op,
    class: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let raw = instance(RawSecretKey, linker);
    let translate = matches!(op, Op::Translate);
    let error = if translate {
        Builtin::Crypto(InvalidKey)
    } else {
        INVALID
    };
    for (kind, owner, len, name) in [
        (jca::DES_FACTORY, DesKeySpec, 8, "DES"),
        (jca::DESEDE_FACTORY, DesEdeKeySpec, 24, "DESede"),
    ] {
        let spec = instance(owner, linker);
        field(class, 1, 0, code);
        code.extend([W::I32Const(kind), W::I32Eq, W::If(BlockType::Empty)]);
        if matches!(op, Op::Generate) {
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(spec)),
                W::If(BlockType::Empty),
            ]);
            field(spec, 0, 1, code);
            code.extend([W::LocalSet(temp), W::Else]);
            let generic = instance(SecretKeySpec, linker);
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(generic)),
                W::I32Eqz,
            ]);
            reject(error, "Inappropriate key specification", linker, code);
            field(generic, 0, 1, code);
            code.extend([W::LocalSet(temp), W::End]);
        } else {
            nonnull_with(1, error, linker, code);
            for (method, expected) in [("getAlgorithm", name), ("getFormat", "RAW")] {
                code.extend([
                    literal(expected, linker),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Crypto(Key), method, STRING, linker)?),
                    W::Call(virtual_call(
                        Builtin::String,
                        "equalsIgnoreCase",
                        "(Ljava/lang/String;)Z",
                        linker,
                    )?),
                    W::I32Eqz,
                ]);
                reject(error, "Inappropriate key format/algorithm", linker, code);
            }
            if translate {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(raw)),
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
            } else {
                nonnull_with(
                    2,
                    if owner == DesKeySpec {
                        INVALID
                    } else {
                        Builtin::NullPointerException
                    },
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(2),
                    W::Call(linker.class_mirror(spec).1),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "isAssignableFrom",
                        "(Ljava/lang/Class;)Z",
                        linker,
                    )?),
                    W::I32Eqz,
                ]);
                reject(error, "Inappropriate key specification", linker, code);
            }
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Crypto(Key),
                    "getEncoded",
                    "()[B",
                    linker,
                )?),
                W::LocalSet(temp),
            ]);
        }
        nonnull_with(temp, error, linker, code);
        let extract = matches!(op, Op::Spec);
        code.extend([
            W::LocalGet(temp),
            cast(bytes),
            W::I32Const(0),
            W::I32Const(len),
            W::I32Const(if extract {
                jca::DES_COPY
            } else {
                jca::DES_ADJUST
            }),
            W::Call(linker.import(Import::DesMaterial)),
        ]);
        reject(
            error,
            if extract {
                "Secret key has wrong size"
            } else if translate {
                "Cannot translate key"
            } else {
                "Wrong key size"
            },
            linker,
            code,
        );
        if extract {
            code.push(W::StructNew(spec));
        } else {
            code.extend([literal(name, linker), W::I32Const(0), W::StructNew(raw)]);
        }
        code.extend([W::Return, W::End]);
    }
    Ok(())
}

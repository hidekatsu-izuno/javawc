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
        (SecretKeyFactory, "generateSecret", "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;") => Self::Generate,
        (SecretKeyFactory, "getKeySpec", "(Ljavax/crypto/SecretKey;Ljava/lang/Class;)Ljava/security/spec/KeySpec;") => Self::Spec,
    }

    pub(super) fn flags(self, class: Class) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bridge => BRIDGE | SYNTHETIC,
                Self::Open(_) => STATIC,
                Self::Clear | Self::Generate | Self::Spec => FINAL,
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
                    code.extend([W::I32Const(0), W::StructNew(instance(DhParameters, linker))]);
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
                let password = i == 0 && owner != PbeParameters;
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
            Self::Generate | Self::Spec => {
                let generate = matches!(self, Self::Generate);
                let spec = instance(PbeKeySpec, linker);
                let key = instance(PbeKeyImpl, linker);
                let source = if generate { spec } else { key };
                let temp = if generate { 2 } else { 3 };
                let bytes = linker.classes.load("[B")?;
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(source)),
                    W::I32Eqz,
                ]);
                fail_if(INVALID, linker, code);
                if !generate {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(linker.class_mirror(spec).1),
                        W::RefEq,
                        W::I32Eqz,
                    ]);
                    fail_if(INVALID, linker, code);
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
                    field(class, 0, 0, code);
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

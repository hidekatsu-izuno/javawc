//! Public JCA key interfaces and their OpenSSL-backed component accessors.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::{collections::constructor, http, instant::static_call};

const BIG: &str = "()Ljava/math/BigInteger;";
const PARAMS: &str = "()Ljava/security/spec/AlgorithmParameterSpec;";
const DSA: &str = "()Ljava/security/interfaces/DSAParams;";
const EC: &str = "()Ljava/security/spec/ECParameterSpec;";
const NAMED: &str = "()Ljava/security/spec/NamedParameterSpec;";
const POINT: &str = "()Ljava/security/spec/ECPoint;";
const ED_POINT: &str = "()Ljava/security/spec/EdECPoint;";
const OPTIONAL: &str = "()Ljava/util/Optional;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Abstract,
    DefaultParams(u16),
    Bridge(Class, &'static str),
    Integer(i32),
    DsaParameters,
    EcParameters,
    Point,
    EdPoint,
    NamedParameters,
    SecretBytes,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DsaKey, "getParams", DSA) => Self::Abstract,
        (DsaKeyPairGenerator, "initialize", "(Ljava/security/interfaces/DSAParams;Ljava/security/SecureRandom;)V" | "(IZLjava/security/SecureRandom;)V") => Self::Abstract,
        (DsaParams, "getP" | "getQ" | "getG", BIG) => Self::Abstract,
        (DsaPrivateKey, "getX", BIG) => Self::Abstract,
        (DsaPublicKey, "getY", BIG) => Self::Abstract,
        (DsaPrivateKey | DsaPublicKey, "getParams", DSA) => Self::DefaultParams(25),
        (DsaPrivateKey | DsaPublicKey, "getParams", PARAMS) => Self::Bridge(DsaKey, DSA),
        (EcKey, "getParams", EC) => Self::Abstract,
        (EcPrivateKey, "getS", BIG) => Self::Abstract,
        (EcPublicKey, "getW", POINT) => Self::Abstract,
        (EcPrivateKey | EcPublicKey, "getParams", EC) => Self::DefaultParams(25),
        (EcPrivateKey | EcPublicKey, "getParams", PARAMS) => Self::Bridge(EcKey, EC),
        (EdEcKey, "getParams", NAMED) => Self::Abstract,
        (EdEcPrivateKey, "getBytes", OPTIONAL) => Self::Abstract,
        (EdEcPublicKey, "getPoint", ED_POINT) => Self::Abstract,
        (EdEcPrivateKey | EdEcPublicKey, "getParams", NAMED) => Self::DefaultParams(25),
        (EdEcPrivateKey | EdEcPublicKey, "getParams", PARAMS) => Self::Bridge(EdEcKey, NAMED),
        (RsaKey, "getModulus", BIG) => Self::Abstract,
        (RsaKey, "getParams", PARAMS) => Self::DefaultParams(8),
        (RsaPrivateKey | RsaPublicKey, "getParams", PARAMS) => Self::DefaultParams(25),
        (RsaPrivateKey, "getPrivateExponent", BIG) => Self::Abstract,
        (RsaPublicKey | RsaPrivateCrtKey | RsaMultiPrimePrivateCrtKey, "getPublicExponent", BIG) => Self::Abstract,
        (RsaPrivateCrtKey | RsaMultiPrimePrivateCrtKey, "getPrimeP" | "getPrimeQ" | "getPrimeExponentP" | "getPrimeExponentQ" | "getCrtCoefficient", BIG) => Self::Abstract,
        (RsaMultiPrimePrivateCrtKey, "getOtherPrimeInfo", "()[Ljava/security/spec/RSAOtherPrimeInfo;") => Self::Abstract,
        (XecKey, "getParams", PARAMS) => Self::Abstract,
        (XecPrivateKey, "getScalar", OPTIONAL) => Self::Abstract,
        (XecPublicKey, "getU", BIG) => Self::Abstract,
        (XecPrivateKey | XecPublicKey, "getParams", PARAMS) => Self::DefaultParams(25),

        (RsaPrivateImpl | RsaSimplePrivateImpl | RsaPublicImpl, "getModulus", BIG) => Self::Integer(0),
        (RsaPrivateImpl | RsaPublicImpl, "getPublicExponent", BIG) => Self::Integer(1),
        (RsaPrivateImpl | RsaSimplePrivateImpl, "getPrivateExponent", BIG) => Self::Integer(2),
        (RsaPrivateImpl, "getPrimeP", BIG) => Self::Integer(3),
        (RsaPrivateImpl, "getPrimeQ", BIG) => Self::Integer(4),
        (RsaPrivateImpl, "getPrimeExponentP", BIG) => Self::Integer(5),
        (RsaPrivateImpl, "getPrimeExponentQ", BIG) => Self::Integer(6),
        (RsaPrivateImpl, "getCrtCoefficient", BIG) => Self::Integer(7),
        (DsaPrivateImpl | DsaPublicImpl, "getParams", DSA) => Self::DsaParameters,
        (DsaPublicImpl, "getY", BIG) => Self::Integer(3),
        (DsaPrivateImpl, "getX", BIG) => Self::Integer(4),
        (EcPrivateImpl | EcPublicImpl, "getParams", EC) => Self::EcParameters,
        (EcPublicImpl, "getW", POINT) => Self::Point,
        (EcPrivateImpl, "getS", BIG) => Self::Integer(9),
        (EdEcPrivateImpl | EdEcPublicImpl, "getParams", NAMED) => Self::NamedParameters,
        (EdEcPublicImpl, "getPoint", ED_POINT) => Self::EdPoint,
        (EdEcPrivateImpl, "getBytes", OPTIONAL) => Self::SecretBytes,
        (XecPrivateImpl | XecPublicImpl, "getParams", PARAMS) => Self::NamedParameters,
        (XecPrivateImpl, "getScalar", OPTIONAL) => Self::SecretBytes,
        (XecPublicImpl, "getU", BIG) => Self::Integer(0),
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bridge(..) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::DefaultParams(release) => release,
            Self::Bridge(..) => 25,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let private = owner.parent() == Builtin::Crypto(PrivateKeyImpl);
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::DefaultParams(_) => code.push(W::RefNull(RefType::EQREF.heap_type)),
            Self::Bridge(key, desc) => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Crypto(key),
                    "getParams",
                    desc,
                    linker,
                )?),
            ]),
            Self::SecretBytes | Self::NamedParameters => {
                let named = matches!(self, Self::NamedParameters);
                let witness = linker.classes.load(if named { "[C" } else { "[B" })?;
                native(class, code);
                code.extend([
                    W::I32Const(private as i32),
                    W::I32Const(named as i32),
                    W::I32Const(0),
                    W::ArrayNewDefault(witness),
                    W::Call(linker.import(Import::SecurityKeyBytes)),
                ]);
                if named {
                    code.extend([
                        cast(witness),
                        W::StructNew(linker.runtime_string()),
                        W::StructNew(instance(NamedParameterSpec, linker)),
                    ]);
                } else {
                    code.push(W::Call(static_call(
                        class,
                        Builtin::Http(http::Class::Optional),
                        "ofNullable",
                        "(Ljava/lang/Object;)Ljava/util/Optional;",
                        linker,
                    )?));
                }
            }
            _ => {
                // Each inner constructor leaves its result under the receiver
                // on the stack, so one temporary suffices even for an EC curve.
                locals.extend([PAYLOAD, EXTERN]);
                let key = KeyParts { class, private };
                match self {
                    Self::Integer(index) => key.integer(index, linker, code),
                    Self::DsaParameters => {
                        let init = key.start(
                            DsaParameterSpec,
                            "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V",
                            linker,
                            code,
                        )?;
                        for index in 0..3 {
                            key.integer(index, linker, code);
                        }
                        code.push(W::Call(init));
                    }
                    Self::EcParameters => key.ec_parameters(linker, code)?,
                    Self::Point => key.point(7, linker, code)?,
                    Self::EdPoint => {
                        let init =
                            key.start(EdEcPoint, "(ZLjava/math/BigInteger;)V", linker, code)?;
                        key.small_integer(1, linker, code)?;
                        key.integer(0, linker, code);
                        code.push(W::Call(init));
                    }
                    _ => unreachable!(),
                }
            }
        }
        Ok(locals)
    }
}

struct KeyParts {
    class: u32,
    private: bool,
}

impl KeyParts {
    fn start<R: Read + Seek>(
        &self,
        kind: Class,
        desc: &str,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<u32> {
        let (ty, init) = constructor(self.class, Builtin::Crypto(kind), desc, linker)?;
        code.extend([W::StructNewDefault(ty), W::LocalTee(1), W::LocalGet(1)]);
        Ok(init)
    }

    fn integer<R: Read + Seek>(
        &self,
        index: i32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        native(self.class, code);
        code.extend([
            W::I32Const(self.private as i32),
            W::I32Const(index),
            W::Call(linker.import(Import::SecurityKeyComponent)),
            W::LocalTee(2),
            W::RefIsNull,
        ]);
        fail_if(Builtin::Crypto(ProviderException), linker, code);
        code.extend([W::LocalGet(2), W::StructNew(instance(BigInteger, linker))]);
    }

    fn small_integer<R: Read + Seek>(
        &self,
        index: i32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        self.integer(index, linker, code);
        code.push(W::Call(virtual_call(
            Builtin::Crypto(BigInteger),
            "intValue",
            "()I",
            linker,
        )?));
        Ok(())
    }

    fn point<R: Read + Seek>(
        &self,
        first: i32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let init = self.start(
            EcPoint,
            "(Ljava/math/BigInteger;Ljava/math/BigInteger;)V",
            linker,
            code,
        )?;
        self.integer(first, linker, code);
        self.integer(first + 1, linker, code);
        code.push(W::Call(init));
        Ok(())
    }

    fn ec_parameters<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let params = self.start(EcParameterSpec, "(Ljava/security/spec/EllipticCurve;Ljava/security/spec/ECPoint;Ljava/math/BigInteger;I)V", linker, code)?;
        let curve = self.start(
            EllipticCurve,
            "(Ljava/security/spec/ECField;Ljava/math/BigInteger;Ljava/math/BigInteger;)V",
            linker,
            code,
        )?;
        let field = self.start(EcFieldFp, "(Ljava/math/BigInteger;)V", linker, code)?;
        self.integer(0, linker, code);
        code.push(W::Call(field));
        self.integer(1, linker, code);
        self.integer(2, linker, code);
        code.push(W::Call(curve));
        self.point(3, linker, code)?;
        self.integer(5, linker, code);
        self.small_integer(6, linker, code)?;
        code.push(W::Call(params));
        Ok(())
    }
}

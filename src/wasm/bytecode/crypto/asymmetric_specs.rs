//! Java key and algorithm parameter objects. Key material stays in guest arrays.
use super::*;
use crate::wasm::bytecode::instant::static_call;

const INVALID: Builtin = Builtin::IllegalArgumentException;
const OTHER: &str = "[Ljava/security/spec/RSAOtherPrimeInfo;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Init(u32, u16),
    Get(u32, u16),
    Clone(u32, &'static str, bool),
    Encoded(bool, bool),
    Text,
    Binary(Option<bool>),
    Equal,
    Hash,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DsaGenParameterSpec, "<init>", "(II)V") => Self::Init(2, 8),
        (DsaGenParameterSpec, "<init>", "(III)V") => Self::Init(3, 8),
        (DsaGenParameterSpec, "getPrimePLength", "()I") => Self::Get(0, 8),
        (DsaGenParameterSpec, "getSubprimeQLength", "()I") => Self::Get(1, 8),
        (DsaGenParameterSpec, "getSeedLength", "()I") => Self::Get(2, 8),
        (DsaPrivateKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(4, 8),
        (DsaPrivateKeySpec, "getX", "()Ljava/math/BigInteger;") => Self::Get(0, 8),
        (DsaPrivateKeySpec, "getP", "()Ljava/math/BigInteger;") => Self::Get(1, 8),
        (DsaPrivateKeySpec, "getQ", "()Ljava/math/BigInteger;") => Self::Get(2, 8),
        (DsaPrivateKeySpec, "getG", "()Ljava/math/BigInteger;") => Self::Get(3, 8),
        (DsaPublicKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(4, 8),
        (DsaPublicKeySpec, "getY", "()Ljava/math/BigInteger;") => Self::Get(0, 8),
        (DsaPublicKeySpec, "getP", "()Ljava/math/BigInteger;") => Self::Get(1, 8),
        (DsaPublicKeySpec, "getQ", "()Ljava/math/BigInteger;") => Self::Get(2, 8),
        (DsaPublicKeySpec, "getG", "()Ljava/math/BigInteger;") => Self::Get(3, 8),
        (EcPrivateKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/security/spec/ECParameterSpec;)V") => Self::Init(2, 8),
        (EcPrivateKeySpec, "getS", "()Ljava/math/BigInteger;") => Self::Get(0, 8),
        (EcPrivateKeySpec, "getParams", "()Ljava/security/spec/ECParameterSpec;") => Self::Get(1, 8),
        (EcPublicKeySpec, "<init>", "(Ljava/security/spec/ECPoint;Ljava/security/spec/ECParameterSpec;)V") => Self::Init(2, 8),
        (EcPublicKeySpec, "getW", "()Ljava/security/spec/ECPoint;") => Self::Get(0, 8),
        (EcPublicKeySpec, "getParams", "()Ljava/security/spec/ECParameterSpec;") => Self::Get(1, 8),
        (EdDsaParameterSpec, "<init>", "(Z)V") => Self::Init(1, 15),
        (EdDsaParameterSpec, "<init>", "(Z[B)V") => Self::Init(2, 15),
        (EdDsaParameterSpec, "isPrehash", "()Z") => Self::Get(0, 15),
        (EdDsaParameterSpec, "getContext", "()Ljava/util/Optional;") => Self::Clone(1, "[B", true),
        (EdEcPrivateKeySpec, "<init>", "(Ljava/security/spec/NamedParameterSpec;[B)V") => Self::Init(2, 15),
        (EdEcPrivateKeySpec, "getParams", "()Ljava/security/spec/NamedParameterSpec;") => Self::Get(0, 15),
        (EdEcPrivateKeySpec, "getBytes", "()[B") => Self::Clone(1, "[B", false),
        (EdEcPublicKeySpec, "<init>", "(Ljava/security/spec/NamedParameterSpec;Ljava/security/spec/EdECPoint;)V") => Self::Init(2, 15),
        (EdEcPublicKeySpec, "getParams", "()Ljava/security/spec/NamedParameterSpec;") => Self::Get(0, 15),
        (EdEcPublicKeySpec, "getPoint", "()Ljava/security/spec/EdECPoint;") => Self::Get(1, 15),
        (RsaKeyGenParameterSpec, "<init>", "(ILjava/math/BigInteger;)V") => Self::Init(2, 8),
        (RsaKeyGenParameterSpec, "<init>", "(ILjava/math/BigInteger;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init(3, 11),
        (RsaKeyGenParameterSpec, "getKeysize", "()I") => Self::Get(0, 8),
        (RsaKeyGenParameterSpec, "getPublicExponent", "()Ljava/math/BigInteger;") => Self::Get(1, 8),
        (RsaKeyGenParameterSpec, "getKeyParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(2, 11),
        (RsaMultiPrimePrivateCrtKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;[Ljava/security/spec/RSAOtherPrimeInfo;)V") => Self::Init(9, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;[Ljava/security/spec/RSAOtherPrimeInfo;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init(10, 11),
        (RsaMultiPrimePrivateCrtKeySpec, "getPublicExponent", "()Ljava/math/BigInteger;") => Self::Get(3, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getPrimeP", "()Ljava/math/BigInteger;") => Self::Get(4, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getPrimeQ", "()Ljava/math/BigInteger;") => Self::Get(5, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getPrimeExponentP", "()Ljava/math/BigInteger;") => Self::Get(6, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getPrimeExponentQ", "()Ljava/math/BigInteger;") => Self::Get(7, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getCrtCoefficient", "()Ljava/math/BigInteger;") => Self::Get(8, 8),
        (RsaMultiPrimePrivateCrtKeySpec, "getOtherPrimeInfo", "()[Ljava/security/spec/RSAOtherPrimeInfo;") => Self::Clone(9, OTHER, false),
        (RsaPrivateCrtKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(8, 8),
        (RsaPrivateCrtKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init(9, 11),
        (RsaPrivateCrtKeySpec, "getPublicExponent", "()Ljava/math/BigInteger;") => Self::Get(3, 8),
        (RsaPrivateCrtKeySpec, "getPrimeP", "()Ljava/math/BigInteger;") => Self::Get(4, 8),
        (RsaPrivateCrtKeySpec, "getPrimeQ", "()Ljava/math/BigInteger;") => Self::Get(5, 8),
        (RsaPrivateCrtKeySpec, "getPrimeExponentP", "()Ljava/math/BigInteger;") => Self::Get(6, 8),
        (RsaPrivateCrtKeySpec, "getPrimeExponentQ", "()Ljava/math/BigInteger;") => Self::Get(7, 8),
        (RsaPrivateCrtKeySpec, "getCrtCoefficient", "()Ljava/math/BigInteger;") => Self::Get(8, 8),
        (RsaPrivateKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(2, 8),
        (RsaPrivateKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init(3, 11),
        (RsaPrivateKeySpec, "getModulus", "()Ljava/math/BigInteger;") => Self::Get(0, 8),
        (RsaPrivateKeySpec, "getPrivateExponent", "()Ljava/math/BigInteger;") => Self::Get(1, 8),
        (RsaPrivateKeySpec, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(2, 11),
        (RsaPublicKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(2, 8),
        (RsaPublicKeySpec, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init(3, 11),
        (RsaPublicKeySpec, "getModulus", "()Ljava/math/BigInteger;") => Self::Get(0, 8),
        (RsaPublicKeySpec, "getPublicExponent", "()Ljava/math/BigInteger;") => Self::Get(1, 8),
        (RsaPublicKeySpec, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(2, 11),
        (XecPrivateKeySpec, "<init>", "(Ljava/security/spec/AlgorithmParameterSpec;[B)V") => Self::Init(2, 11),
        (XecPrivateKeySpec, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(0, 11),
        (XecPrivateKeySpec, "getScalar", "()[B") => Self::Clone(1, "[B", false),
        (XecPublicKeySpec, "<init>", "(Ljava/security/spec/AlgorithmParameterSpec;Ljava/math/BigInteger;)V") => Self::Init(2, 11),
        (XecPublicKeySpec, "getParams", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(0, 11),
        (XecPublicKeySpec, "getU", "()Ljava/math/BigInteger;") => Self::Get(1, 11),
        (EcFieldF2m, "<init>", "(I)V") => Self::Binary(None),
        (EcFieldF2m, "<init>", "(ILjava/math/BigInteger;)V") => Self::Binary(Some(true)),
        (EcFieldF2m, "<init>", "(I[I)V") => Self::Binary(Some(false)),
        (EcFieldF2m, "getM"|"getFieldSize", "()I") => Self::Get(0,8),
        (EcFieldF2m, "getReductionPolynomial", "()Ljava/math/BigInteger;") => Self::Get(1,8),
        (EcFieldF2m, "getMidTermsOfReductionPolynomial", "()[I") => Self::Clone(2,"[I",false),
        (EcFieldF2m, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (EcFieldF2m, "hashCode", "()I") => Self::Hash,
        (EncodedKeySpec, "<init>", "([B)V") => Self::Encoded(false, false),
        (EncodedKeySpec | Pkcs8KeySpec | X509KeySpec, "<init>", "([BLjava/lang/String;)V") => Self::Encoded(true, class==EncodedKeySpec),
        (EncodedKeySpec, "getAlgorithm", "()Ljava/lang/String;") => Self::Get(1, 9),
        (Pkcs8KeySpec | X509KeySpec, "getEncoded", "()[B") => Self::Clone(0, "[B", false),
        (PssParameterSpec | MgfParameterSpec, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Encoded(_, true)) {
            crate::java::classfile::PROTECTED
        } else {
            PUBLIC
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Init(_, n) | Self::Get(_, n) => n,
            Self::Encoded(true, _) => 9,
            Self::Text => 11,
            _ => 8,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Get(i, _) => field(class, i, 0, c),
            Self::Clone(i, ty, optional) => {
                field(class, i, 0, c);
                c.push(W::LocalSet(1));
                clone_array(l.classes.load(ty)?, 1, 2, 3, true, c);
                c.push(W::LocalGet(2));
                if optional {
                    c.push(W::Call(static_call(
                        class,
                        Builtin::Http(crate::wasm::bytecode::http::Class::Optional),
                        "ofNullable",
                        "(Ljava/lang/Object;)Ljava/util/Optional;",
                        l,
                    )?));
                }
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Encoded(alg, _) => {
                nonnull(1, l, c);
                if alg {
                    nonnull(2, l, c);
                    c.extend([
                        W::LocalGet(2),
                        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                    ]);
                    fail_if(INVALID, l, c);
                    set_field(class, 1, [W::LocalGet(2)], c);
                }
                let out = 2 + u32::from(alg);
                clone_array(l.classes.load("[B")?, 1, out, out + 1, false, c);
                set_field(class, 0, [W::LocalGet(out)], c);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Init(n, _) => {
                let mut slots: Vec<_> = (1..=n).collect();
                let mut array = None;
                match owner {
                    DsaGenParameterSpec => {
                        if n == 2 {
                            slots.push(2);
                        }
                        for (i, (p, q)) in [(1024, 160), (2048, 224), (2048, 256), (3072, 256)]
                            .into_iter()
                            .enumerate()
                        {
                            c.extend([
                                W::LocalGet(1),
                                W::I32Const(p),
                                W::I32Eq,
                                W::LocalGet(2),
                                W::I32Const(q),
                                W::I32Eq,
                                W::I32And,
                            ]);
                            if i > 0 {
                                c.push(W::I32Or);
                            }
                        }
                        c.push(W::I32Eqz);
                        if n == 3 {
                            c.extend([W::LocalGet(3), W::LocalGet(2), W::I32LtS, W::I32Or]);
                        }
                        fail_if(INVALID, l, c);
                    }
                    RsaPrivateCrtKeySpec | RsaMultiPrimePrivateCrtKeySpec => {
                        let multi = owner == RsaMultiPrimePrivateCrtKeySpec;
                        let params = if multi { 10 } else { 9 };
                        // Inherited modulus, private exponent and optional parameters precede CRT data.
                        slots = vec![1, 3, if n == params { params } else { 0 }, 2, 4, 5, 6, 7, 8];
                        if multi {
                            for i in 1..=8 {
                                nonnull(i, l, c);
                            }
                            c.extend([
                                W::LocalGet(9),
                                W::RefIsNull,
                                W::I32Eqz,
                                W::If(BlockType::Empty),
                            ]);
                            array_length(9, l.classes.load(OTHER)?, c);
                            c.push(W::I32Eqz);
                            fail_if(INVALID, l, c);
                            c.push(W::End);
                            slots.push(9);
                            array = Some((9, OTHER));
                        }
                    }
                    EdDsaParameterSpec if n == 2 => {
                        nonnull(2, l, c);
                        array_length(2, l.classes.load("[B")?, c);
                        c.extend([W::I32Const(255), W::I32GtU]);
                        fail_if(Builtin::Crypto(InvalidParameter), l, c);
                        array = Some((2, "[B"));
                    }
                    EdEcPrivateKeySpec | XecPrivateKeySpec | EdEcPublicKeySpec
                    | XecPublicKeySpec | EcPrivateKeySpec | EcPublicKeySpec => {
                        nonnull(1, l, c);
                        nonnull(2, l, c);
                        if matches!(owner, EdEcPrivateKeySpec | XecPrivateKeySpec) {
                            array = Some((2, "[B"));
                        }
                        if owner == EcPublicKeySpec {
                            let infinity =
                                l.object_constant(Builtin::Crypto(EcPoint), "POINT_INFINITY");
                            c.extend([
                                W::Call(l.initialize(infinity.owner)),
                                W::LocalGet(1),
                                W::GlobalGet(infinity.index),
                                W::RefEq,
                            ]);
                            fail_if(INVALID, l, c);
                        }
                    }
                    _ => {}
                }
                if let Some((src, ty)) = array {
                    clone_array(l.classes.load(ty)?, src, n + 1, n + 2, true, c);
                    c.extend([W::LocalGet(n + 1), W::LocalSet(src)]);
                }
                for (i, src) in slots.into_iter().enumerate() {
                    if src != 0 {
                        set_field(class, i as u32, [W::LocalGet(src)], c);
                    }
                }
                if array.is_some() {
                    return Ok(vec![PAYLOAD, ValType::I32]);
                }
            }
            Self::Binary(kind) => {
                c.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
                fail_if(INVALID, l, c);
                set_field(class, 0, [W::LocalGet(1)], c);
                if let Some(poly) = kind {
                    return binary_field(poly, l, c);
                }
            }
            Self::Equal => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, c);
                field(class, 0, 1, c);
                c.push(W::I32Eq);
                field(class, 1, 0, c);
                field(class, 1, 1, c);
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Objects,
                        "equals",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                        l,
                    )?),
                    W::I32And,
                ]);
            }
            Self::Hash => {
                field(class, 0, 0, c);
                c.push(W::I32Const(5));
                field(class, 1, 0, c);
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Objects,
                        "hashCode",
                        "(Ljava/lang/Object;)I",
                        l,
                    )?),
                    W::I32Add,
                    W::I32Shl,
                ]);
            }
            Self::Text => {
                let pss = owner == PssParameterSpec;
                c.push(literal(
                    if pss {
                        "PSSParameterSpec[hashAlgorithm="
                    } else {
                        "MGF1ParameterSpec[hashAlgorithm="
                    },
                    l,
                ));
                field(class, 0, 0, c);
                if pss {
                    c.push(literal(", maskGenAlgorithm=", l));
                    field(class, 2, 0, c);
                    c.push(W::LocalSet(1));
                    crate::wasm::bytecode::concat::object_string(1, l, c)?;
                    let decimal = static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        l,
                    )?;
                    for (i, label) in [(3, ", saltLength="), (4, ", trailerField=")] {
                        c.push(literal(label, l));
                        field(class, i, 0, c);
                        c.push(W::Call(decimal));
                    }
                }
                c.extend([
                    literal("]", l),
                    W::Call(l.concatenate_strings(if pss { 9 } else { 3 })),
                ]);
                if pss {
                    return Ok(vec![PAYLOAD]);
                }
            }
        }
        Ok(vec![])
    }
}

// ECFieldF2m stores the field size, reduction polynomial and descending
// midterm indices. All polynomial conversions use BigInteger's public API.
fn binary_field<R: Read + Seek>(
    polynomial: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let big = Builtin::Crypto(BigInteger);
    let class = l.classes.load_builtin(Builtin::Crypto(EcFieldF2m));
    let ints = l.classes.load("[I")?;
    nonnull(2, l, c);
    if polynomial {
        let test = virtual_call(big, "testBit", "(I)Z", l)?;
        let clear = virtual_call(big, "clearBit", "(I)Ljava/math/BigInteger;", l)?;
        let low = virtual_call(big, "getLowestSetBit", "()I", l)?;
        let count = virtual_call(big, "bitCount", "()I", l)?;
        c.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::Call(test),
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(test),
            W::I32And,
            W::I32Eqz,
        ]);
        fail_if(INVALID, l, c);
        c.extend([
            W::LocalGet(2),
            W::Call(count),
            W::I32Const(2),
            W::I32Sub,
            W::LocalSet(5),
        ]);
        check_count(l, c);
        c.extend([
            W::LocalGet(5),
            W::ArrayNewDefault(ints),
            W::LocalSet(3),
            W::LocalGet(2),
            W::I32Const(0),
            W::Call(clear),
            W::LocalGet(1),
            W::Call(clear),
            W::LocalSet(4),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            cast(ints),
            W::LocalGet(5),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(5),
            W::LocalGet(4),
            W::Call(low),
            W::LocalTee(6),
            W::ArraySet(ints),
            W::LocalGet(4),
            W::LocalGet(6),
            W::Call(clear),
            W::LocalSet(4),
            W::LocalGet(5),
            W::BrIf(0),
            W::End,
            W::LocalGet(2),
            W::LocalSet(4),
        ]);
    } else {
        let set = virtual_call(big, "setBit", "(I)Ljava/math/BigInteger;", l)?;
        array_length(2, ints, c);
        c.push(W::LocalSet(5));
        check_count(l, c);
        clone_array(ints, 2, 3, 5, false, c);
        let one = l.object_constant(big, "ONE");
        c.extend([
            W::Call(l.initialize(one.owner)),
            W::GlobalGet(one.index),
            W::LocalGet(1),
            W::Call(set),
            W::LocalSet(4),
            W::LocalGet(1),
            W::LocalSet(6),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            cast(ints),
            W::LocalGet(7),
            W::ArrayGet(ints),
            W::LocalTee(8),
            W::LocalGet(6),
            W::I32GeS,
            W::LocalGet(8),
            W::I32Const(1),
            W::I32LtS,
            W::I32Or,
        ]);
        fail_if(INVALID, l, c);
        c.extend([
            W::LocalGet(4),
            W::LocalGet(8),
            W::LocalTee(6),
            W::Call(set),
            W::LocalSet(4),
            W::LocalGet(7),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(7),
            W::LocalGet(5),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
    }
    set_field(class, 1, [W::LocalGet(4)], c);
    set_field(class, 2, [W::LocalGet(3)], c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn check_count<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Ne,
        W::LocalGet(5),
        W::I32Const(3),
        W::I32Ne,
        W::I32And,
    ]);
    fail_if(INVALID, l, c);
}

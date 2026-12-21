//! Initialized AlgorithmParameters supplied to JSSE constraint callbacks.
//! Keep the immutable spec in the payload slot and derive fresh DER on demand.
use super::*;
use crate::wasm::archive_runtime::tls_algorithms::FFDHE;
use W::*;
use openssl::dh::Dh;
use openssl::{
    bn::{BigNum, BigNumContext},
    ec::EcGroup,
    nid::Nid,
};

const CURVES: [(&str, &str, Nid, &[u8]); 3] = [
    (
        "secp256r1",
        "1.2.840.10045.3.1.7",
        Nid::X9_62_PRIME256V1,
        &[6, 8, 42, 134, 72, 206, 61, 3, 1, 7],
    ),
    (
        "secp384r1",
        "1.3.132.0.34",
        Nid::SECP384R1,
        &[6, 5, 43, 129, 4, 0, 34],
    ),
    (
        "secp521r1",
        "1.3.132.0.35",
        Nid::SECP521R1,
        &[6, 5, 43, 129, 4, 0, 35],
    ),
];
const HASHES: [(&str, &str, u8); 3] = [
    ("sha256", "SHA-256", 32),
    ("sha384", "SHA-384", 48),
    ("sha512", "SHA-512", 64),
];
const EC: i32 = jce::PARAM_GCM + 1;
const PSS: i32 = EC + CURVES.len() as i32;

const DH: i32 = PSS + HASHES.len() as i32;

pub(in crate::wasm::bytecode::crypto) fn kind(algorithm: &str, name: &str) -> Option<i32> {
    match algorithm {
        "DiffieHellman" => FFDHE
            .iter()
            .position(|g| g.0 == name)
            .map(|i| DH + i as i32),
        "EC" => CURVES
            .iter()
            .position(|curve| curve.0 == name)
            .map(|i| EC + i as i32),
        "RSASSA-PSS" => HASHES
            .iter()
            .position(|hash| name.ends_with(hash.0))
            .map(|i| PSS + i as i32),
        _ => None,
    }
}

pub(in crate::wasm::bytecode::crypto) fn emit<R: Read + Seek>(
    kind: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if kind >= DH {
        // Defer materializing the large integers until getParameterSpec.
        c.extend([
            literal("DiffieHellman", l),
            I32Const(kind),
            literal(FFDHE[(kind - DH) as usize].0, l),
        ]);
    } else if kind < PSS {
        let (name, oid, _, _) = CURVES[(kind - EC) as usize];
        let curve = if l.classes.target_release() >= 25 {
            name
        } else {
            oid
        };
        c.extend([
            literal("EC", l),
            I32Const(kind),
            literal(curve, l),
            StructNew(instance(EcGenParameterSpec, l)),
        ]);
    } else {
        let (_, hash, salt) = HASHES[(kind - PSS) as usize];
        c.extend([
            literal("RSASSA-PSS", l),
            I32Const(kind),
            literal(hash, l),
            literal("MGF1", l),
            literal(hash, l),
            StructNew(instance(MgfParameterSpec, l)),
            I32Const(salt.into()),
            I32Const(1),
            StructNew(instance(PssParameterSpec, l)),
        ]);
    }
    c.extend([I32Const(0), NULL, NULL, StructNew(instance(AlgorithmParameters, l))]);
}

pub(super) fn encoded(class: u32, bytes: u32, c: &mut Vec<W<'static>>) -> Result<()> {
    let mut return_der = |kind: i32, der: &[u8]| {
        field(class, KIND, 0, c);
        c.extend([I32Const(kind), I32Eq, If(BlockType::Empty)]);
        c.extend(der.iter().map(|&b| I32Const(b.into())));
        c.extend([
            ArrayNewFixed {
                array_type_index: bytes,
                array_size: der.len() as u32,
            },
            Return,
            End,
        ]);
    };
    for (i, curve) in CURVES.iter().enumerate() {
        return_der(EC + i as i32, curve.3);
    }
    for (i, &(_, _, salt)) in HASHES.iter().enumerate() {
        // RSASSA-PSS-params with matching SHA-2 and MGF1 digests, default trailer.
        let hash = [
            0x30,
            13,
            6,
            9,
            96,
            134,
            72,
            1,
            101,
            3,
            4,
            2,
            i as u8 + 1,
            5,
            0,
        ];
        let mut der = vec![0x30, 52, 0xa0, 15];
        der.extend(hash);
        der.extend([0xa1, 28, 0x30, 26, 6, 9, 42, 134, 72, 134, 247, 13, 1, 1, 8]);
        der.extend(hash);
        der.extend([0xa2, 3, 2, 1, salt]);
        return_der(PSS + i as i32, &der);
    }
    for (i, &(_, pem)) in FFDHE.iter().enumerate() {
        return_der(DH + i as i32, &Dh::params_from_pem(pem)?.params_to_der()?);
    }
    Ok(())
}

pub(super) fn spec<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, KIND, 0, c);
    c.extend([
        I32Const(jce::PARAM_CERT_PSS),
        I32Eq,
        If(BlockType::Empty),
        LocalGet(2),
        cast(l.classes.load("[B")?),
        I32Const(0),
        ArrayNewDefault(l.classes.load("[C")?),
        Call(l.import(Import::CertificatePssSpec)),
        LocalSet(4),
        StructNew(l.runtime_string()),
        StructNew(instance(MgfParameterSpec, l)),
        LocalSet(3),
        StructNew(l.runtime_string()),
        literal("MGF1", l),
        LocalGet(3),
        LocalGet(4),
        I32Const(1),
        StructNew(instance(PssParameterSpec, l)),
        LocalSet(2),
        End,
    ]);
    field(class, KIND, 0, c);
    c.extend([I32Const(DH), I32GeS, If(BlockType::Empty)]);
    let spec = instance(DhParameters, l);
    c.extend([
        LocalGet(1),
        Call(l.class_mirror(spec).1),
        Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    fail_if(SPEC_ERROR, l, c);
    let (big, init) = crate::wasm::bytecode::collections::constructor(
        class,
        Builtin::Crypto(BigInteger),
        "(Ljava/lang/String;I)V",
        l,
    )?;
    for (i, &(_, pem)) in FFDHE.iter().enumerate() {
        let group = Dh::params_from_pem(pem)?;
        field(class, KIND, 0, c);
        c.extend([I32Const(DH + i as i32), I32Eq, If(BlockType::Empty)]);
        for value in [group.prime_p(), group.generator()] {
            c.extend([
                l.new_object(big),
                LocalTee(3),
                literal(value.to_hex_str()?.as_ref(), l),
                I32Const(16),
                Call(init),
                LocalGet(3),
            ]);
        }
        c.extend([I32Const(0), StructNew(spec), Return, End]);
    }
    c.push(End);
    let ec = instance(EcParameterSpec, l);
    field(class, KIND, 0, c);
    c.extend([I32Const(EC), I32GeS, If(BlockType::Empty)]);
    field(class, KIND, 0, c);
    c.extend([I32Const(PSS), I32LtS, If(BlockType::Empty)]);
    for accepted in [
        ec,
        l.classes
            .load_builtin(Builtin::Crypto(AlgorithmParameterSpec)),
        l.classes.load_builtin(Builtin::Object),
    ] {
        c.extend([LocalGet(1), Call(l.class_mirror(accepted).1), RefEq]);
        if accepted != ec {
            c.push(I32Or);
        }
    }
    c.push(If(BlockType::Empty));
    for (i, curve) in CURVES.iter().enumerate() {
        field(class, KIND, 0, c);
        c.extend([I32Const(EC + i as i32), I32Eq, If(BlockType::Empty)]);
        explicit_curve(class, curve.2, l, c)?;
        c.extend([Return, End]);
    }
    c.extend([End, End, End]);
    field(class, KIND, 0, c);
    c.extend([I32Const(jce::PARAM_GCM), I32GtS]);
    field(class, KIND, 0, c);
    c.extend([
        I32Const(jce::PARAM_CERT_PSS),
        I32LeS,
        I32Or,
        If(BlockType::Empty),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    fail_if(SPEC_ERROR, l, c);
    c.extend([LocalGet(2), Return, End]);
    Ok(())
}

// Resolve the public domain parameters from the platform's named group.
// Only constants are embedded. No key material or native pointer is retained.
fn explicit_curve<R: Read + Seek>(
    class: u32,
    nid: Nid,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let group = EcGroup::from_curve_name(nid)?;
    let mut ctx = BigNumContext::new()?;
    let [mut p, mut a, mut b, mut x, mut y, mut n] = [
        BigNum::new()?,
        BigNum::new()?,
        BigNum::new()?,
        BigNum::new()?,
        BigNum::new()?,
        BigNum::new()?,
    ];
    group.components_gfp(&mut p, &mut a, &mut b, &mut ctx)?;
    group
        .generator_opt()
        .ok_or_else(|| anyhow::anyhow!("missing EC generator"))?
        .affine_coordinates_gfp(&group, &mut x, &mut y, &mut ctx)?;
    group.order(&mut n, &mut ctx)?;
    let (big, init) = crate::wasm::bytecode::collections::constructor(
        class,
        Builtin::Crypto(BigInteger),
        "(Ljava/lang/String;)V",
        l,
    )?;
    for (i, number) in [p, a, b, x, y, n].iter().enumerate() {
        c.extend([
            l.new_object(big),
            LocalTee(3),
            literal(number.to_dec_str()?.as_ref(), l),
            Call(init),
            LocalGet(3),
        ]);
        match i {
            0 => c.push(StructNew(instance(EcFieldFp, l))),
            2 => c.extend([NULL, StructNew(instance(EllipticCurve, l))]),
            4 => c.push(StructNew(instance(EcPoint, l))),
            _ => {}
        }
    }
    c.extend([I32Const(1), StructNew(instance(EcParameterSpec, l))]);
    Ok(())
}

//! Check a verified certificate path in trust-anchor to leaf order.
use super::*;
use crate::wasm::bytecode::{
    collections::Class as C, documents::virtual_call, instant::static_call,
};
use W::*;

const PREPARED: u32 = 4;
const INDEX: u32 = 6;
const CERT: u32 = 7;
// Scratch slots are reused by endpoint validation after this block.
const USAGE: u32 = 9;
const SET: u32 = 10;
const KEY: u32 = 11;
const RULES: u32 = 12;
const PATH: u32 = 13;
const PREVIOUS: u32 = 14;
const ALGORITHM: u32 = 15;
const PARAMETERS: u32 = 16;
const E: BlockType = BlockType::Empty;

// Both connection-aware trust managers share slots 4..8 for chain preparation.
// PKIX reuses slots 9..12 after validation and has a List without the anchor.
#[derive(Clone, Copy)]
pub(super) enum Path {
    Native { client: bool, array: u32 },
    Pkix { list: u32, result: u32, status: u32 },
}

pub(super) fn verify<R: Read + Seek>(
    class: u32,
    connection: Connection,
    source: Path,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let owner = match connection {
        Connection::Engine => SslEngine,
        Connection::Socket => SslSocket,
    };
    let error = Builtin::Crypto(CertificateException);
    let rules = Builtin::Crypto(AlgorithmConstraints);
    let primitive = Builtin::Crypto(CryptoPrimitive);
    let ty = l.classes.load_builtin(primitive);
    let singleton = static_call(
        class,
        Builtin::Collections(C::EnumSet),
        "of",
        "(Ljava/lang/Enum;)Ljava/util/EnumSet;",
        l,
    )?;
    let certificate = Builtin::Crypto(X509Certificate);
    let usage = l.classes.load("[Z")?;
    let modern = l.classes.target_release() >= 21;
    c.extend([
        LocalGet(3),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        NULL,
        Else,
        LocalGet(3),
        Call(virtual_call(
            Builtin::Crypto(owner),
            "getSSLParameters",
            "()Ljavax/net/ssl/SSLParameters;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Crypto(SslParameters),
            "getAlgorithmConstraints",
            "()Ljava/security/AlgorithmConstraints;",
            l,
        )?),
        End,
        LocalTee(RULES),
        RefIsNull,
        I32Eqz,
        If(E),
    ]);
    let list_type = Builtin::Collections(C::List);
    match source {
        Path::Native { client, array } => {
            native(class, c);
            c.extend([
                LocalGet(PREPARED),
                cast(array),
                I32Const(client.into()),
                StructNewDefault(instance(CertificateImpl, l)),
                Call(l.import(Import::TlsTrustPath)),
                LocalTee(PATH),
                cast(array),
                ArrayLen,
                LocalTee(INDEX),
                I32Eqz,
            ]);
            fail_if(error, l, c);
            // The native path ends in the trusted certificate.
            c.extend([LocalGet(INDEX), I32Const(1), I32Sub, LocalSet(INDEX)]);
        }
        Path::Pkix {
            list,
            result,
            status,
        } => {
            c.extend([
                LocalGet(list),
                LocalTee(PATH),
                Call(virtual_call(list_type, "size", "()I", l)?),
                LocalSet(INDEX),
                LocalGet(status),
                I32Const(super::pkix_manager::NEEDS_BUILDER),
                I32Eq,
                If(E),
                // A PKIX builder initializes the algorithm checker with the
                // selected trust anchor. A supplied chain starts with no key.
                LocalGet(result),
                Call(virtual_call(
                    Builtin::Crypto(PkixValidatorResult),
                    "getTrustAnchor",
                    "()Ljava/security/cert/TrustAnchor;",
                    l,
                )?),
                LocalTee(PREVIOUS),
                Call(virtual_call(
                    Builtin::Crypto(TrustAnchor),
                    "getTrustedCert",
                    "()Ljava/security/cert/X509Certificate;",
                    l,
                )?),
                LocalTee(CERT),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                LocalGet(PREVIOUS),
                Call(virtual_call(
                    Builtin::Crypto(TrustAnchor),
                    "getCAPublicKey",
                    "()Ljava/security/PublicKey;",
                    l,
                )?),
                Else,
                LocalGet(CERT),
                Call(virtual_call(
                    Builtin::Crypto(Certificate),
                    "getPublicKey",
                    "()Ljava/security/PublicKey;",
                    l,
                )?),
                End,
                LocalSet(PREVIOUS),
                End,
            ]);
        }
    }
    c.extend([
        Call(l.initialize(ty)),
        Block(E),
        Loop(E),
        LocalGet(INDEX),
        I32Eqz,
        BrIf(1),
        LocalGet(PATH),
    ]);
    if let Path::Native { array, .. } = source {
        c.push(cast(array));
    }
    c.extend([LocalGet(INDEX), I32Const(1), I32Sub, LocalTee(INDEX)]);
    c.push(match source {
        Path::Native { array, .. } => ArrayGet(array),
        Path::Pkix { .. } => Call(virtual_call(list_type, "get", "(I)Ljava/lang/Object;", l)?),
    });
    c.extend([
        LocalTee(CERT),
        Call(virtual_call(
            certificate,
            "getSigAlgName",
            "()Ljava/lang/String;",
            l,
        )?),
        LocalSet(ALGORITHM),
        NULL,
        LocalSet(PARAMETERS),
        literal("RSASSA-PSS", l),
        LocalGet(ALGORITHM),
        Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        If(E),
        LocalGet(CERT),
        Call(virtual_call(certificate, "getSigAlgParams", "()[B", l)?),
        LocalTee(PARAMETERS),
        RefIsNull,
    ]);
    fail_if(error, l, c);
    // Validate and copy the certificate DER before exposing it to the policy.
    // Reuse the same parameters object for both checks on older JDKs.
    let kind = jca::cipher::PARAM_CERT_PSS;
    c.extend([
        I32Const(kind),
        I32Const(0),
        I32Const(1),
        LocalGet(PARAMETERS),
        cast(l.classes.load("[B")?),
        RefNull(ARRAY),
        Call(l.import(Import::CipherParametersDer)),
        LocalSet(PARAMETERS),
        Drop,
    ]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(ALGORITHM),
        I32Const(kind),
        LocalGet(PARAMETERS),
        I32Const(0),
        RefNull(crate::wasm::bytecode::link::NULL_REF),
        RefNull(crate::wasm::bytecode::link::NULL_REF),
        StructNew(instance(AlgorithmParameters, l)),
        LocalSet(PARAMETERS),
        End,
        LocalGet(CERT),
        Call(virtual_call(
            Builtin::Crypto(Certificate),
            "getPublicKey",
            "()Ljava/security/PublicKey;",
            l,
        )?),
        LocalSet(KEY),
    ]);
    // Java 21+ checks the signature with its issuer first. Older releases
    // check the signature name, then the subject key, then the issuer key.
    if modern {
        c.extend([LocalGet(PREVIOUS), RefIsNull, If(E)]);
    }
    c.extend([
        LocalGet(RULES),
        GlobalGet(l.object_constant(primitive, "SIGNATURE").index),
        Call(singleton),
        LocalGet(ALGORITHM),
        LocalGet(PARAMETERS),
        Call(virtual_call(
            rules,
            "permits",
            "(Ljava/util/Set;Ljava/lang/String;Ljava/security/AlgorithmParameters;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    rejected(source, modern, l, c);
    if modern {
        c.push(Else);
        issuer(class, source, l, c)?;
        c.push(End);
    }
    c.extend([
        LocalGet(CERT),
        Call(virtual_call(certificate, "getKeyUsage", "()[Z", l)?),
        LocalSet(USAGE),
        Call(l.class_mirror(ty).1),
        Call(static_call(
            class,
            Builtin::Collections(C::EnumSet),
            "noneOf",
            "(Ljava/lang/Class;)Ljava/util/EnumSet;",
            l,
        )?),
        LocalSet(SET),
    ]);
    let set = Builtin::Collections(C::Set);
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?;
    for (name, bits) in [
        ("SIGNATURE", &[0, 1, 5, 6][..]),
        ("KEY_ENCAPSULATION", &[2]),
        ("PUBLIC_KEY_ENCRYPTION", &[3]),
        ("KEY_AGREEMENT", &[4]),
    ] {
        c.extend([
            LocalGet(USAGE),
            RefIsNull,
            If(BlockType::Result(ValType::I32)),
            I32Const(1),
            Else,
        ]);
        for (n, &bit) in bits.iter().enumerate() {
            c.extend([
                LocalGet(USAGE),
                cast(usage),
                I32Const(bit),
                ArrayGetU(usage),
            ]);
            if n > 0 {
                c.push(I32Or);
            }
        }
        c.extend([
            End,
            If(E),
            LocalGet(SET),
            GlobalGet(l.object_constant(primitive, name).index),
            Call(add),
            Drop,
            End,
        ]);
    }
    c.extend([LocalGet(SET), Call(virtual_call(set, "isEmpty", "()Z", l)?)]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(RULES),
        LocalGet(SET),
        LocalGet(KEY),
        Call(virtual_call(
            rules,
            "permits",
            "(Ljava/util/Set;Ljava/security/Key;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    rejected(source, false, l, c);
    if !modern {
        c.extend([LocalGet(PREVIOUS), RefIsNull, I32Eqz, If(E)]);
        issuer(class, source, l, c)?;
        c.push(End);
    }
    c.extend([LocalGet(KEY), LocalSet(PREVIOUS), Br(0), End, End]);
    Ok(vec![
        PAYLOAD;
        match source {
            Path::Native { .. } => 8,
            Path::Pkix { .. } => 4,
        }
    ])
}

// Retry only a builder path rejected by permits(). A supplied chain
// must fail immediately, and application exceptions must propagate.
fn rejected<R: Read + Seek>(
    source: Path,
    nested: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(If(E));
    if let Path::Pkix { status, .. } = source {
        // Exit the denial branch, optional signature branch, certificate
        // loop, enclosing block and constraints guard to retry the builder.
        c.extend([
            LocalGet(status),
            I32Const(super::pkix_manager::NEEDS_BUILDER),
            I32Eq,
            BrIf(4 + u32::from(nested)),
        ]);
    }
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Crypto(CertificateException)),
    ));
    c.push(End);
}

fn issuer<R: Read + Seek>(
    class: u32,
    source: Path,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(RULES), GlobalGet(l.object_constant(Builtin::Crypto(CryptoPrimitive),"SIGNATURE").index),
        Call(static_call(class,Builtin::Collections(C::EnumSet),"of","(Ljava/lang/Enum;)Ljava/util/EnumSet;",l)?),
        LocalGet(ALGORITHM), LocalGet(PREVIOUS), LocalGet(PARAMETERS),
        Call(virtual_call(Builtin::Crypto(AlgorithmConstraints),"permits","(Ljava/util/Set;Ljava/lang/String;Ljava/security/Key;Ljava/security/AlgorithmParameters;)Z",l)?), I32Eqz]);
    rejected(source, true, l, c);
    Ok(())
}

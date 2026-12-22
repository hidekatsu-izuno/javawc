//! JCE service contracts, immutable encapsulation results and key generation.
use super::*;
mod agreement;
mod epki;
mod kdf;
mod kem;
mod sealed;
pub(super) mod services;
pub(super) mod spi;
use services::*;
use crate::java::classfile::PROTECTED;
use crate::wasm::bytecode::{
    collections::constructor, documents::virtual_call_from, instant::static_call, link::NULL_REF,
    security_domain::Class as Security,
};
use W::*;

use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const PROVIDER: Builtin = Builtin::SecurityDomain(Security::Provider);
const RANDOM: Builtin = Builtin::Crypto(SecureRandom);
const SPI: Builtin = Builtin::Crypto(KeyGeneratorSpi);
const RANDOM_INIT: &str = "(Ljava/security/SecureRandom;)V";
const SIZE_INIT: &str = "(ILjava/security/SecureRandom;)V";
const PARAM_INIT: &str =
    "(Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V";
const GENERATE: &str = "()Ljavax/crypto/SecretKey;";
const ALG: u32 = 0;
const PROVIDER_ID: u32 = 1;
const ENGINE: u32 = 2;
const RNG: u32 = 3;
const KEY_ALG: u32 = 4;
const BITS: u32 = 5;
const DEFAULT_BITS: u32 = 6;

#[derive(Clone, Copy)]
pub(super) enum Op {
    Abstract(bool),
    Empty(bool),
    Encapsulate,
    Bytes(u32),
    Key,
    Construct,
    Service(Class, u8),
    NativeAgreement(Class, &'static str),
    Agreement(&'static str, &'static str, bool),
    ExemptionInit(&'static str),
    Allowed,
    OutputSize,
    Blob(u32),
    NoExemption,
    Open(u8),
    Policy(bool),
    Read(u32),
    Init(&'static str, bool),
    Generate,
    Spi(spi::SpiOp),
    Kdf(kdf::KdfOp),
    Kem(kem::KemOp),
    Sealed(sealed::SealedOp),
    Epki(epki::EpkiOp),
}
impl Op {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (KeyGeneratorSpi|KeyAgreementSpi|SecretKeyFactorySpi|ExemptionMechanismSpi,"<init>","()V")=>Self::Empty(false),
    (KeyGeneratorSpi,"engineInit",RANDOM_INIT|SIZE_INIT|PARAM_INIT)=>Self::Abstract(false),
    (KeyGeneratorSpi,"engineGenerateKey",GENERATE)=>Self::Abstract(false),
    (DhAgreement | EcAgreement | XdhAgreement | X25519Agreement | X448Agreement,"<init>","()V")=>Self::Empty(false),
    (DhAgreement | EcAgreement | XdhAgreement | X25519Agreement | X448Agreement,"engineInit",WITH_RANDOM | SPEC_RANDOM)=>Self::NativeAgreement(class, if descriptor == WITH_RANDOM { WITH_RANDOM } else { SPEC_RANDOM }),
    (DhAgreement | EcAgreement | XdhAgreement | X25519Agreement | X448Agreement,"engineDoPhase",PHASE)=>Self::NativeAgreement(class, PHASE),
    (DhAgreement | EcAgreement | XdhAgreement | X25519Agreement | X448Agreement,"engineGenerateSecret","()[B" | "([BI)I" | SECRET)=>Self::NativeAgreement(class, match descriptor { SECRET => SECRET, "()[B" => "()[B", _ => "([BI)I" }),
    (KeyAgreementSpi,"engineInit","(Ljava/security/Key;Ljava/security/SecureRandom;)V"|"(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V")=>Self::Abstract(false),
    (KeyAgreementSpi,"engineDoPhase","(Ljava/security/Key;Z)Ljava/security/Key;")=>Self::Abstract(false),
    (KeyAgreementSpi,"engineGenerateSecret","()[B"|"([BI)I"|"(Ljava/lang/String;)Ljavax/crypto/SecretKey;")=>Self::Abstract(false),
    (SecretKeyFactorySpi,"engineGenerateSecret","(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;")=>Self::Abstract(false),
    (SecretKeyFactorySpi,"engineGetKeySpec","(Ljavax/crypto/SecretKey;Ljava/lang/Class;)Ljava/security/spec/KeySpec;")=>Self::Abstract(false),
    (SecretKeyFactorySpi,"engineTranslateKey","(Ljavax/crypto/SecretKey;)Ljavax/crypto/SecretKey;")=>Self::Abstract(false),
    (ExemptionMechanismSpi,"engineGetOutputSize","(I)I")=>Self::Abstract(false),
    (ExemptionMechanismSpi,"engineInit","(Ljava/security/Key;)V"|"(Ljava/security/Key;Ljava/security/AlgorithmParameters;)V"|"(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V")=>Self::Abstract(false),
    (ExemptionMechanismSpi,"engineGenExemptionBlob","()[B"|"([BI)I")=>Self::Abstract(false),
    (KdfSpi,"<init>","(Ljavax/crypto/KDFParameters;)V")=>Self::Empty(true),
    (KdfSpi,"engineGetParameters","()Ljavax/crypto/KDFParameters;")=>Self::Abstract(false),
    (KdfSpi,"engineDeriveKey","(Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/SecretKey;")=>Self::Abstract(false),
    (KdfSpi,"engineDeriveData","(Ljava/security/spec/AlgorithmParameterSpec;)[B")=>Self::Abstract(false),
    (KemSpi,"engineNewEncapsulator","(Ljava/security/PublicKey;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)Ljavax/crypto/KEMSpi$EncapsulatorSpi;")=>Self::Abstract(true),
    (KemSpi,"engineNewDecapsulator","(Ljava/security/PrivateKey;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/KEMSpi$DecapsulatorSpi;")=>Self::Abstract(true),
    (EncapsulatorSpi|DecapsulatorSpi,"engineSecretSize"|"engineEncapsulationSize","()I")=>Self::Abstract(true),
    (EncapsulatorSpi,"engineEncapsulate","(IILjava/lang/String;)Ljavax/crypto/KEM$Encapsulated;")=>Self::Abstract(true),
    (DecapsulatorSpi,"engineDecapsulate","([BIILjava/lang/String;)Ljavax/crypto/SecretKey;")=>Self::Abstract(true),
    (Encapsulated,"<init>","(Ljavax/crypto/SecretKey;[B[B)V")=>Self::Encapsulate,
    (Encapsulated,"key",GENERATE)=>Self::Key,
    (Encapsulated,"encapsulation"|"params","()[B")=>Self::Bytes(if name=="params" {2}else{1}),
    (Cipher,"getMaxAllowedKeyLength","(Ljava/lang/String;)I")=>Self::Policy(false),
    (Cipher,"getMaxAllowedParameterSpec","(Ljava/lang/String;)Ljava/security/spec/AlgorithmParameterSpec;")=>Self::Policy(true),
    (KeyAgreement,"<init>","(Ljavax/crypto/KeyAgreementSpi;Ljava/security/Provider;Ljava/lang/String;)V")=>Self::Construct,
    (KeyAgreement,"getInstance","(Ljava/lang/String;)Ljavax/crypto/KeyAgreement;")=>Self::Service(KeyAgreement,0),
    (KeyAgreement,"getInstance","(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyAgreement;")=>Self::Service(KeyAgreement,1),
    (KeyAgreement,"getInstance","(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/KeyAgreement;")=>Self::Service(KeyAgreement,2),
    (ExemptionMechanism,"<init>","(Ljavax/crypto/ExemptionMechanismSpi;Ljava/security/Provider;Ljava/lang/String;)V")=>Self::Construct,
    (ExemptionMechanism,"getInstance","(Ljava/lang/String;)Ljavax/crypto/ExemptionMechanism;")=>Self::Service(ExemptionMechanism,0),
    (ExemptionMechanism,"getInstance","(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/ExemptionMechanism;")=>Self::Service(ExemptionMechanism,1),
    (ExemptionMechanism,"getInstance","(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/ExemptionMechanism;")=>Self::Service(ExemptionMechanism,2),
    (KeyAgreement,"getAlgorithm",STRING)=>Self::Read(ALG),
    (KeyAgreement | ExemptionMechanism,"getProvider","()Ljava/security/Provider;")=>Self::Read(PROVIDER_ID),
    (KeyAgreement,"init",KEY | WITH_RANDOM)=>Self::Agreement("engineInit", WITH_RANDOM, descriptor==KEY),
    (KeyAgreement,"init",SPEC | SPEC_RANDOM)=>Self::Agreement("engineInit", SPEC_RANDOM, descriptor==SPEC),
    (KeyAgreement,"doPhase",PHASE)=>Self::Agreement("engineDoPhase", PHASE, false),
    (KeyAgreement,"generateSecret","()[B")=>Self::Agreement("engineGenerateSecret","()[B",false),
    (KeyAgreement,"generateSecret","([BI)I")=>Self::Agreement("engineGenerateSecret","([BI)I",false),
    (KeyAgreement,"generateSecret",SECRET)=>Self::Agreement("engineGenerateSecret",SECRET,false),
    (Cipher,"getExemptionMechanism","()Ljavax/crypto/ExemptionMechanism;")=>Self::NoExemption,
    (ExemptionMechanism,"getName",STRING)=>Self::Read(ALG),
    (ExemptionMechanism,"init",KEY)=>Self::ExemptionInit(KEY),
    (ExemptionMechanism,"init",SPEC)=>Self::ExemptionInit(SPEC),
    (ExemptionMechanism,"init",PARAMETERS)=>Self::ExemptionInit(PARAMETERS),
    (ExemptionMechanism,"isCryptoAllowed","(Ljava/security/Key;)Z")=>Self::Allowed,
    (ExemptionMechanism,"getOutputSize","(I)I")=>Self::OutputSize,
    (ExemptionMechanism,"genExemptionBlob","()[B")=>Self::Blob(0),
    (ExemptionMechanism,"genExemptionBlob","([B)I")=>Self::Blob(1),
    (ExemptionMechanism,"genExemptionBlob","([BI)I")=>Self::Blob(2),
    (KeyGenerator,"<init>","(Ljavax/crypto/KeyGeneratorSpi;Ljava/security/Provider;Ljava/lang/String;)V")=>Self::Construct,
    (KeyGenerator,"getInstance","(Ljava/lang/String;)Ljavax/crypto/KeyGenerator;")=>Self::Open(0),
    (KeyGenerator,"getInstance","(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;")=>Self::Open(1),
    (KeyGenerator,"getInstance","(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/KeyGenerator;")=>Self::Open(2),
    (KeyGenerator,"getAlgorithm",STRING)=>Self::Read(ALG),
    (KeyGenerator,"getProvider","()Ljava/security/Provider;")=>Self::Read(PROVIDER_ID),
    (KeyGenerator,"init",RANDOM_INIT)=>Self::Init(RANDOM_INIT,false),
    (KeyGenerator,"init",SIZE_INIT|"(I)V")=>Self::Init(SIZE_INIT,descriptor=="(I)V"),
    (KeyGenerator,"init",PARAM_INIT|"(Ljava/security/spec/AlgorithmParameterSpec;)V")=>Self::Init(PARAM_INIT,descriptor!=PARAM_INIT),
    (KeyGenerator,"generateKey",GENERATE)=>Self::Generate,
    }
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| spi::SpiOp::operation(class, name, descriptor).map(Self::Spi))
            .or_else(|| kdf::KdfOp::operation(class, name, descriptor).map(Self::Kdf))
            .or_else(|| kem::KemOp::operation(class, name, descriptor).map(Self::Kem))
            .or_else(|| sealed::SealedOp::operation(class, name, descriptor).map(Self::Sealed))
            .or_else(|| epki::EpkiOp::operation(class, name, descriptor).map(Self::Epki))
    }
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(spi::SpiOp::operation_signatures(class))
            .chain(kdf::KdfOp::operation_signatures(class))
            .chain(kem::KemOp::operation_signatures(class))
            .chain(sealed::SealedOp::operation_signatures(class))
            .chain(epki::EpkiOp::operation_signatures(class))
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Kdf(_) => 25,
            Self::Kem(_) => 21,
            Self::Epki(op) => op.since(),
            _ => 8,
        }
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Spi(op) => op.flags(),
            Self::Kdf(op) => op.flags(),
            Self::Kem(op) => op.flags(),
            Self::Sealed(op) => op.flags(),
            Self::Epki(op) => op.flags(),
            Self::Abstract(interface) => ABSTRACT | if interface { PUBLIC } else { PROTECTED },
            Self::Empty(true) | Self::Construct => PROTECTED,
            Self::Service(..) | Self::Open(_) | Self::Policy(_) => PUBLIC | STATIC | FINAL,
            Self::Agreement(..) | Self::ExemptionInit(_) | Self::Allowed | Self::OutputSize | Self::Blob(_) | Self::NoExemption => PUBLIC | FINAL,
            Self::Read(_) | Self::Init(..) | Self::Generate => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract(_) => c.push(Unreachable),
            Self::Empty(_) => {}
            Self::Construct => {
                for (i, arg) in [(ALG, 3), (PROVIDER_ID, 2), (ENGINE, 1)] {
                    set_field(id, i, [LocalGet(arg)], c);
                }
            }
            Self::Service(owner, mode) => return services::open_service(owner, mode, id, l, c),
            Self::NoExemption => c.push(RefNull(NULL_REF)),
            Self::NativeAgreement(kind, desc) => return agreement::emit(kind, desc, id, l, c),
            Self::Agreement(name, desc, implicit) => return services::agreement(name, desc, implicit, id, l, c),
            Self::ExemptionInit(_) | Self::Allowed | Self::OutputSize | Self::Blob(_) => services::exemption(self, id, l, c)?,
            Self::Open(mode) => return open(id, mode, l, c),
            Self::Policy(spec) => return policy(spec, l, c),
            Self::Spi(op) => return op.emit(id, l, c),
            Self::Kdf(op) => return op.emit(id, l, c),
            Self::Kem(op) => return op.emit(id, l, c),
            Self::Sealed(op) => return op.emit(id, l, c),
            Self::Epki(op) => return op.emit(id, l, c),

            Self::Encapsulate => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                let bytes = l.classes.load("[B")?;
                set_field(id, 0, [LocalGet(1)], c);
                for i in 1..=2 {
                    clone_array(bytes, i + 1, 3 + i, 6, i == 2, c);
                    set_field(id, i, [LocalGet(3 + i)], c);
                }
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Key => field(id, 0, 0, c),
            Self::Bytes(slot) => {
                field(id, slot, 0, c);
                c.push(LocalSet(1));
                clone_array(l.classes.load("[B")?, 1, 2, 3, true, c);
                c.push(LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Read(slot) => field(id, slot, 0, c),
            Self::Init(desc, implicit) => {
                let rng = if desc == RANDOM_INIT { 1 } else { 2 };
                if implicit {
                    new_rng(id, rng, l, c)?;
                    c.push(LocalSet(rng));
                }
                field(id, ENGINE, 0, c);
                c.extend([RefIsNull, I32Eqz, If(E)]);
                field(id, ENGINE, 0, c);
                c.extend((1..=rng).map(LocalGet));
                c.extend([
                    Call(virtual_call_from(id, SPI, "engineInit", desc, l)?),
                    Return,
                    End,
                ]);
                if desc == PARAM_INIT {
                    throw(Builtin::Crypto(InvalidParameters), l, c);
                } else {
                    if desc == SIZE_INIT {
                        validate_size(id, l, c)?;
                        set_field(id, BITS, [LocalGet(1)], c);
                    } else {
                        c.extend([LocalGet(0), cast(id)]);
                        field(id, DEFAULT_BITS, 0, c);
                        c.push(StructSet {
                            struct_type_index: id,
                            field_index: BITS,
                        });
                    }
                    set_field(id, RNG, [LocalGet(rng)], c);
                }
                if implicit {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Generate => {
                field(id, ENGINE, 0, c);
                c.extend([RefIsNull, I32Eqz, If(E)]);
                field(id, ENGINE, 0, c);
                c.extend([
                    Call(virtual_call_from(
                        id,
                        SPI,
                        "engineGenerateKey",
                        GENERATE,
                        l,
                    )?),
                    Return,
                    End,
                ]);
                field(id, RNG, 0, c);
                c.extend([RefIsNull, If(E), LocalGet(0), cast(id)]);
                new_rng(id, 1, l, c)?;
                c.extend([
                    StructSet {
                        struct_type_index: id,
                        field_index: RNG,
                    },
                    End,
                ]);
                let bytes = l.classes.load("[B")?;
                field(id, RNG, 0, c);
                field(id, BITS, 0, c);
                c.extend([
                    I32Const(7),
                    I32Add,
                    I32Const(3),
                    I32ShrU,
                    ArrayNewDefault(bytes),
                    LocalTee(1),
                    Call(virtual_call(RANDOM, "nextBytes", "([B)V", l)?),
                ]);
                let (ty, ctor) = constructor(
                    id,
                    Builtin::Crypto(SecretKeySpec),
                    "([BLjava/lang/String;)V",
                    l,
                )?;
                c.extend([StructNewDefault(ty), LocalTee(2), LocalGet(1)]);
                field(id, KEY_ALG, 0, c);
                c.push(Call(ctor));
                // SecretKeySpec cloned the bytes. Clear the temporary key array.
                c.extend([LocalGet(1), cast(bytes), I32Const(0), I32Const(0)]);
                array_length(1, bytes, c);
                c.extend([ArrayFill(bytes), LocalGet(2)]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}
fn new_rng<R: Read + Seek>(id: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (ty, ctor) = constructor(id, RANDOM, "()V", l)?;
    // The target local is the last argument for implicit init and slot 1 for generate.
    c.extend([
        StructNewDefault(ty),
        LocalTee(slot),
        Call(ctor),
        LocalGet(slot),
    ]);
    Ok(())
}
fn validate_size<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let eq = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    let bad = Builtin::Crypto(InvalidParameter);
    field(id, KEY_ALG, 0, c);
    c.extend([literal("AES", l), Call(eq), If(E)]);
    for size in [128, 192, 256] {
        c.extend([LocalGet(1), I32Const(size), I32Ne]);
        if size != 128 {
            c.push(I32And);
        }
    }
    fail_if(bad, l, c);
    c.push(Else);
    field(id, KEY_ALG, 0, c);
    c.extend([
        literal("ChaCha20", l),
        Call(eq),
        If(E),
        LocalGet(1),
        I32Const(256),
        I32Ne,
    ]);
    fail_if(bad, l, c);
    c.extend([Else, LocalGet(1), I32Const(40), I32LtS]);
    fail_if(bad, l, c);
    c.extend([End, End]);
    Ok(())
}

fn open<R: Read + Seek>(
    id: u32,
    mode: u8,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let spi = provider + 1;
    let lookup = static_call(
        id,
        Builtin::SecurityDomain(Security::Security),
        "getProvider",
        "(Ljava/lang/String;)Ljava/security/Provider;",
        l,
    )?;
    nonnull(0, l, c);
    if mode == 0 {
        c.extend([literal("SunJCE", l), Call(lookup), LocalSet(provider)]);
    } else {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [1, provider, spi], concat, l, c)?;
    }
    let generator = instance(KeyGenerator, l);
    c.extend([
        LocalGet(provider),
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::SecurityDomain(Security::SunJce)),
        )),
        If(E),
    ]);
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    for (name, bits, min) in [
        (
            "AES",
            if l.classes.target_release() >= 21 {
                256
            } else {
                128
            },
            8,
        ),
        ("ChaCha20", 256, 11),
        ("HmacMD5", 512, 8),
        ("HmacSHA1", 512, 8),
        ("HmacSHA224", 224, 8),
        ("HmacSHA256", 256, 8),
        ("HmacSHA384", 384, 8),
        ("HmacSHA512", 512, 8),
        ("HmacSHA512/224", 224, 17),
        ("HmacSHA512/256", 256, 17),
        ("HmacSHA3-224", 224, 17),
        ("HmacSHA3-256", 256, 17),
        ("HmacSHA3-384", 384, 17),
        ("HmacSHA3-512", 512, 17),
    ] {
        if l.classes.target_release() < min {
            continue;
        }
        c.extend([
            LocalGet(0),
            literal(name, l),
            Call(equals),
            If(E),
            LocalGet(0),
            LocalGet(provider),
            RefNull(NULL_REF),
            RefNull(NULL_REF),
            literal(name, l),
            I32Const(bits),
            I32Const(bits),
            StructNew(generator),
            Return,
            End,
        ]);
    }
    let missing = Builtin::Crypto(NoAlgorithm);
    throw(missing, l, c);
    c.push(End);
    c.extend([LocalGet(provider), RefIsNull]);
    fail_if(missing, l, c);
    let get = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        l,
    )?;
    let create = virtual_call(
        Builtin::SecurityDomain(Security::ProviderService),
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        LocalGet(provider),
        literal("KeyGenerator", l),
        LocalGet(0),
        Call(get),
        LocalTee(spi),
        RefIsNull,
    ]);
    fail_if(missing, l, c);
    c.extend([
        LocalGet(spi),
        RefNull(NULL_REF),
        Call(create),
        LocalTee(spi),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(SPI))),
        I32Eqz,
    ]);
    fail_if(missing, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(provider),
        LocalGet(spi),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        I32Const(0),
        I32Const(0),
        StructNew(generator),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn sun_provider<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        literal("SunJCE", l),
        Call(static_call(
            id,
            Builtin::SecurityDomain(Security::Security),
            "getProvider",
            "(Ljava/lang/String;)Ljava/security/Provider;",
            l,
        )?),
    ]);
    Ok(())
}

// The runtime follows the default unlimited JCE policy. Syntax is checked
// independently of whether a provider offers the requested transformation.
fn policy<R: Read + Seek>(spec: bool, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let find = virtual_call(Builtin::String, "indexOf", "(II)I", l)?;
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            Builtin::String,
            "trim",
            "()Ljava/lang/String;",
            l,
        )?),
        LocalTee(0),
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
    ]);
    fail_if(Builtin::Crypto(NoAlgorithm), l, c);
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            Builtin::String,
            "toUpperCase",
            "()Ljava/lang/String;",
            l,
        )?),
        literal("SHA-512/", l),
        Call(virtual_call(
            Builtin::String,
            "indexOf",
            "(Ljava/lang/String;)I",
            l,
        )?),
        LocalSet(1),
        LocalGet(0),
        I32Const(47),
        LocalGet(1),
        I32Const(8),
        I32Add,
        I32Const(0),
        LocalGet(1),
        I32Const(0),
        I32GeS,
        Select,
        Call(find),
        LocalTee(1),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(NoAlgorithm), l, c);
    c.extend([
        LocalGet(1),
        I32Const(0),
        I32GtS,
        If(E),
        LocalGet(0),
        I32Const(47),
        LocalGet(1),
        I32Const(1),
        I32Add,
        Call(find),
        I32Const(0),
        I32LtS,
    ]);
    fail_if(Builtin::Crypto(NoAlgorithm), l, c);
    c.extend([
        End,
        if spec {
            RefNull(NULL_REF)
        } else {
            I32Const(i32::MAX)
        },
    ]);
    Ok(vec![ValType::I32])
}

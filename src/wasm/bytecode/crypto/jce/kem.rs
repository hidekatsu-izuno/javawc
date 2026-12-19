//! Java 21 javax.crypto.KEM, KEM$Encapsulator, and KEM$Decapsulator.
use super::*;

const NULL: W<'static> = RefNull(NULL_REF);
const KEM_SPI: Builtin = Builtin::Crypto(KemSpi);
const ENC_SPI: Builtin = Builtin::Crypto(EncapsulatorSpi);
const DEC_SPI: Builtin = Builtin::Crypto(DecapsulatorSpi);
const KEM_API: Builtin = Builtin::Crypto(Kem);
const ENC_API: Builtin = Builtin::Crypto(KemEncapsulator);
const DEC_API: Builtin = Builtin::Crypto(KemDecapsulator);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);

const KEM_ALG: u32 = 0;
const KEM_PROV: u32 = 1;
const KEM_SPI_SLOT: u32 = 2;
const WRAP_SPI: u32 = 0;
const WRAP_PROV: u32 = 1;

const ENC_FULL: &str = "(Ljava/security/PublicKey;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)Ljavax/crypto/KEM$Encapsulator;";
const DEC_FULL: &str = "(Ljava/security/PrivateKey;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/KEM$Decapsulator;";
const ENCAPSULATE: &str = "(IILjava/lang/String;)Ljavax/crypto/KEM$Encapsulated;";
const DECAPSULATE: &str = "([BIILjava/lang/String;)Ljavax/crypto/SecretKey;";

#[derive(Clone, Copy)]
pub(in super::super) enum KemOp {
    Open(u8),
    Algorithm,
    NewEncapsulator(u8),
    NewDecapsulator(bool),
    ProviderName,
    SecretSize(bool),
    EncapsulationSize(bool),
    Encapsulate(bool),
    Decapsulate(bool),
}

impl KemOp {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Kem, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/KEM;") => Self::Open(0),
        (Kem, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KEM;") => Self::Open(1),
        (Kem, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/KEM;") => Self::Open(2),
        (Kem, "getAlgorithm", STRING) => Self::Algorithm,
        (Kem, "newEncapsulator", "(Ljava/security/PublicKey;)Ljavax/crypto/KEM$Encapsulator;") => Self::NewEncapsulator(0),
        (Kem, "newEncapsulator", "(Ljava/security/PublicKey;Ljava/security/SecureRandom;)Ljavax/crypto/KEM$Encapsulator;") => Self::NewEncapsulator(1),
        (Kem, "newEncapsulator", ENC_FULL) => Self::NewEncapsulator(2),
        (Kem, "newDecapsulator", "(Ljava/security/PrivateKey;)Ljavax/crypto/KEM$Decapsulator;") => Self::NewDecapsulator(false),
        (Kem, "newDecapsulator", DEC_FULL) => Self::NewDecapsulator(true),
        (KemEncapsulator | KemDecapsulator, "providerName", STRING) => Self::ProviderName,
        (KemEncapsulator, "secretSize", "()I") => Self::SecretSize(true),
        (KemDecapsulator, "secretSize", "()I") => Self::SecretSize(false),
        (KemEncapsulator, "encapsulationSize", "()I") => Self::EncapsulationSize(true),
        (KemDecapsulator, "encapsulationSize", "()I") => Self::EncapsulationSize(false),
        (KemEncapsulator, "encapsulate", "()Ljavax/crypto/KEM$Encapsulated;") => Self::Encapsulate(false),
        (KemEncapsulator, "encapsulate", ENCAPSULATE) => Self::Encapsulate(true),
        (KemDecapsulator, "decapsulate", "([B)Ljavax/crypto/SecretKey;") => Self::Decapsulate(false),
        (KemDecapsulator, "decapsulate", DECAPSULATE) => Self::Decapsulate(true),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Open(_) => PUBLIC | STATIC,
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
            Self::Open(mode) => return open_kem(mode, id, l, c),
            Self::Algorithm => field(id, KEM_ALG, 0, c),
            Self::NewEncapsulator(argc) => {
                if argc < 2 {
                    c.extend([LocalGet(0), LocalGet(1), NULL, if argc == 1 { LocalGet(2) } else { NULL }]);
                    c.push(Call(virtual_call(KEM_API, "newEncapsulator", ENC_FULL, l)?));
                } else {
                    nonnull_with(1, Builtin::Crypto(InvalidKey), l, c);
                    field(id, KEM_SPI_SLOT, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        Call(virtual_call(
                            KEM_SPI,
                            "engineNewEncapsulator",
                            "(Ljava/security/PublicKey;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)Ljavax/crypto/KEMSpi$EncapsulatorSpi;",
                            l,
                        )?),
                    ]);
                    field(id, KEM_PROV, 0, c);
                    c.push(StructNew(instance(KemEncapsulator, l)));
                }
            }
            Self::NewDecapsulator(with_spec) => {
                if !with_spec {
                    c.extend([LocalGet(0), LocalGet(1), NULL]);
                    c.push(Call(virtual_call(KEM_API, "newDecapsulator", DEC_FULL, l)?));
                } else {
                    nonnull_with(1, Builtin::Crypto(InvalidKey), l, c);
                    field(id, KEM_SPI_SLOT, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        Call(virtual_call(
                            KEM_SPI,
                            "engineNewDecapsulator",
                            "(Ljava/security/PrivateKey;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/KEMSpi$DecapsulatorSpi;",
                            l,
                        )?),
                    ]);
                    field(id, KEM_PROV, 0, c);
                    c.push(StructNew(instance(KemDecapsulator, l)));
                }
            }
            Self::ProviderName => {
                field(id, WRAP_PROV, 0, c);
                c.extend([RefIsNull, If(E), NULL, Return, End]);
                field(id, WRAP_PROV, 0, c);
                c.push(Call(virtual_call(PROVIDER, "getName", STRING, l)?));
            }
            Self::SecretSize(enc) => {
                field(id, WRAP_SPI, 0, c);
                c.push(Call(virtual_call(
                    if enc { ENC_SPI } else { DEC_SPI },
                    "engineSecretSize",
                    "()I",
                    l,
                )?));
            }
            Self::EncapsulationSize(enc) => {
                field(id, WRAP_SPI, 0, c);
                c.push(Call(virtual_call(
                    if enc { ENC_SPI } else { DEC_SPI },
                    "engineEncapsulationSize",
                    "()I",
                    l,
                )?));
            }
            Self::Encapsulate(slice) => {
                if !slice {
                    c.extend([
                        LocalGet(0),
                        I32Const(0),
                        LocalGet(0),
                        Call(virtual_call(ENC_API, "secretSize", "()I", l)?),
                        literal("Generic", l),
                        Call(virtual_call(ENC_API, "encapsulate", ENCAPSULATE, l)?),
                    ]);
                } else {
                    check_from_to(1, 2, ENC_API, l, c)?;
                    nonnull(3, l, c);
                    field(id, WRAP_SPI, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        Call(virtual_call(ENC_SPI, "engineEncapsulate", ENCAPSULATE, l)?),
                    ]);
                }
            }
            Self::Decapsulate(slice) => {
                nonnull(1, l, c);
                if !slice {
                    c.extend([
                        LocalGet(0),
                        LocalGet(1),
                        I32Const(0),
                        LocalGet(0),
                        Call(virtual_call(DEC_API, "secretSize", "()I", l)?),
                        literal("Generic", l),
                        Call(virtual_call(DEC_API, "decapsulate", DECAPSULATE, l)?),
                    ]);
                } else {
                    check_from_to(2, 3, DEC_API, l, c)?;
                    nonnull(4, l, c);
                    field(id, WRAP_SPI, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        LocalGet(4),
                        Call(virtual_call(DEC_SPI, "engineDecapsulate", DECAPSULATE, l)?),
                    ]);
                }
            }
        }
        Ok(vec![])
    }
}

fn check_from_to<R: Read + Seek>(
    from: u32,
    to: u32,
    owner: Builtin,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(from),
        I32Const(0),
        I32LtS,
        LocalGet(from),
        LocalGet(to),
        I32GtS,
        I32Or,
        LocalGet(to),
        LocalGet(0),
        Call(virtual_call(owner, "secretSize", "()I", l)?),
        I32GtS,
        I32Or,
    ]);
    fail_if(Builtin::IndexOutOfBoundsException, l, c);
    Ok(())
}

fn open_kem<R: Read + Seek>(
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let service = provider + 1;
    let providers = service + 1;
    let index = providers + 1;
    let kem_ty = instance(Kem, l);
    let spi_iface = l.classes.load_builtin(KEM_SPI);
    let missing = Builtin::Crypto(NoAlgorithm);
    let get_service = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        l,
    )?;
    let create = virtual_call(SERVICE, "newInstance", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;

    nonnull(0, l, c);
    if mode != 0 {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [1, provider, service], concat, l, c)?;
    } else {
        let storage = l.classes.load("[Ljava/security/Provider;")?;
        c.extend([
            Call(static_call(id, SECURITY, "getProviders", "()[Ljava/security/Provider;", l)?),
            LocalSet(providers),
            Block(E),
            Loop(E),
            LocalGet(index),
            LocalGet(providers),
            cast(storage),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(providers),
            cast(storage),
            LocalGet(index),
            ArrayGet(storage),
            LocalSet(provider),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
        ]);
    }

    c.extend([
        LocalGet(provider),
        literal("KEM", l),
        LocalGet(0),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
    ]);
    if mode == 0 {
        c.push(BrIf(0));
    } else {
        fail_if(missing, l, c);
    }

    c.extend([LocalGet(service), NULL, Call(create), LocalTee(service)]);
    l.type_test(spi_iface, c);
    c.push(I32Eqz);
    if mode == 0 {
        c.push(BrIf(0));
    } else {
        fail_if(missing, l, c);
    }

    c.extend([
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        StructNew(kem_ty),
    ]);
    if mode == 0 {
        c.extend([Return, End, End]);
        throw(missing, l, c);
        return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]);
    }
    Ok(vec![PAYLOAD; 2])
}

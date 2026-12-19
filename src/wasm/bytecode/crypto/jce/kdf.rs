//! Java 25 javax.crypto.KDF delegating to registered KDFSpi provider services.
use super::*;

const NULL: W<'static> = RefNull(NULL_REF);
const KDF_SPI: Builtin = Builtin::Crypto(KdfSpi);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);

// KDF struct slots: 0: algorithm (String), 1: provider (Provider), 2: spi (KDFSpi)
const KDF_ALG: u32 = 0;
const KDF_PROV: u32 = 1;
const KDF_SPI_SLOT: u32 = 2;

#[derive(Clone, Copy)]
pub(in super::super) enum KdfOp {
    Algorithm,
    ProviderName,
    Parameters,
    Open { mode: u8, params: bool },
    DeriveKey,
    DeriveData,
}

impl KdfOp {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Kdf, "getAlgorithm", STRING) => Self::Algorithm,
        (Kdf, "getProviderName", STRING) => Self::ProviderName,
        (Kdf, "getParameters", "()Ljavax/crypto/KDFParameters;") => Self::Parameters,
        (Kdf, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/KDF;") => Self::Open { mode: 0, params: false },
        (Kdf, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KDF;") => Self::Open { mode: 1, params: false },
        (Kdf, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/KDF;") => Self::Open { mode: 2, params: false },
        (Kdf, "getInstance", "(Ljava/lang/String;Ljavax/crypto/KDFParameters;)Ljavax/crypto/KDF;") => Self::Open { mode: 0, params: true },
        (Kdf, "getInstance", "(Ljava/lang/String;Ljavax/crypto/KDFParameters;Ljava/lang/String;)Ljavax/crypto/KDF;") => Self::Open { mode: 1, params: true },
        (Kdf, "getInstance", "(Ljava/lang/String;Ljavax/crypto/KDFParameters;Ljava/security/Provider;)Ljavax/crypto/KDF;") => Self::Open { mode: 2, params: true },
        (Kdf, "deriveKey", "(Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/SecretKey;") => Self::DeriveKey,
        (Kdf, "deriveData", "(Ljava/security/spec/AlgorithmParameterSpec;)[B") => Self::DeriveData,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Open { .. } => PUBLIC | STATIC,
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
            Self::Algorithm => field(id, KDF_ALG, 0, c),
            Self::ProviderName => {
                field(id, KDF_PROV, 0, c);
                c.extend([RefIsNull, If(E), NULL, Return, End]);
                field(id, KDF_PROV, 0, c);
                c.push(Call(virtual_call(PROVIDER, "getName", STRING, l)?));
            }
            Self::Parameters => {
                field(id, KDF_SPI_SLOT, 0, c);
                c.push(Call(virtual_call_from(
                    id,
                    KDF_SPI,
                    "engineGetParameters",
                    "()Ljavax/crypto/KDFParameters;",
                    l,
                )?));
            }
            Self::DeriveKey => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                ]);
                fail_if(Builtin::IllegalArgumentException, l, c);
                nonnull(2, l, c);
                field(id, KDF_SPI_SLOT, 0, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(2),
                    Call(virtual_call_from(
                        id,
                        KDF_SPI,
                        "engineDeriveKey",
                        "(Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;)Ljavax/crypto/SecretKey;",
                        l,
                    )?),
                ]);
            }
            Self::DeriveData => {
                nonnull(1, l, c);
                field(id, KDF_SPI_SLOT, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call_from(
                        id,
                        KDF_SPI,
                        "engineDeriveData",
                        "(Ljava/security/spec/AlgorithmParameterSpec;)[B",
                        l,
                    )?),
                ]);
            }
            Self::Open { mode, params } => return open_kdf(mode, params, id, l, c),
        }
        Ok(vec![])
    }
}

fn open_kdf<R: Read + Seek>(
    mode: u8,
    has_params: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let arg_count = 1 + u32::from(has_params) + u32::from(mode != 0);
    let prov_arg = 1 + u32::from(has_params);
    let provider = arg_count;
    let service = provider + 1;
    let err = service + 1;
    let saved_iape = err + 1;
    let providers = saved_iape + 1;
    let index = providers + 1;

    let kdf_ty = instance(Kdf, l);
    let spi_ty = l.classes.load_builtin(KDF_SPI);
    let missing = Builtin::Crypto(NoAlgorithm);
    let invalid_params = Builtin::Crypto(InvalidParameters);
    let get_service = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        l,
    )?;
    let create = virtual_call(SERVICE, "newInstance", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let get_cause = virtual_call(Builtin::Throwable, "getCause", "()Ljava/lang/Throwable;", l)?;

    nonnull(0, l, c);
    if mode != 0 {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [prov_arg, provider, service], concat, l, c)?;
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
        literal("KDF", l),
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

    c.push(Block(E));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(service),
        if has_params { LocalGet(1) } else { NULL },
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(spi_ty)),
        If(E),
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        StructNew(kdf_ty),
        Return,
        End,
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(LocalSet(err));
    // Provider$Service.newInstance wraps constructor exceptions in NoSuchAlgorithmException.
    let no_alg_ex = l.exception(missing);
    let iape_ex = l.exception(invalid_params);
    if has_params {
        c.extend([
            LocalGet(err),
            RefTestNonNull(HeapType::Concrete(no_alg_ex)),
            If(E),
            LocalGet(err),
            Call(get_cause),
            LocalTee(service),
            RefTestNonNull(HeapType::Concrete(iape_ex)),
            If(E),
        ]);
        if mode != 0 {
            c.extend([LocalGet(service), Throw(exceptions::TAG)]);
        } else {
            c.extend([
                LocalGet(saved_iape),
                RefIsNull,
                If(E),
                LocalGet(service),
                LocalSet(saved_iape),
                End,
            ]);
        }
        c.extend([End, End]);
    }
    if mode != 0 {
        c.extend([LocalGet(err), Throw(exceptions::TAG)]);
    } else {
        // Non-NoSuchAlgorithmException errors propagate immediately.
        c.extend([
            LocalGet(err),
            RefTestNonNull(HeapType::Concrete(no_alg_ex)),
            I32Eqz,
            If(E),
            LocalGet(err),
            Throw(exceptions::TAG),
            End,
        ]);
    }
    c.push(End);

    if mode == 0 {
        c.extend([Br(0), End, End]);
        if has_params {
            c.extend([
                LocalGet(saved_iape),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(saved_iape),
                Throw(exceptions::TAG),
                End,
            ]);
        }
    }
    throw(missing, l, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

//! Guest JCE provider services. Service instances belong to individual engines.
use super::*;

pub(super) const KEY: &str = "(Ljava/security/Key;)V";
pub(super) const WITH_RANDOM: &str = "(Ljava/security/Key;Ljava/security/SecureRandom;)V";
pub(super) const SPEC: &str = "(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V";
pub(super) const SPEC_RANDOM: &str =
    "(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V";
pub(super) const PARAMETERS: &str = "(Ljava/security/Key;Ljava/security/AlgorithmParameters;)V";
pub(super) const PHASE: &str = "(Ljava/security/Key;Z)Ljava/security/Key;";
pub(super) const SECRET: &str = "(Ljava/lang/String;)Ljavax/crypto/SecretKey;";

pub(super) fn open_service<R: Read + Seek>(
    owner: Class,
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let (kind, spi) = match owner {
        KeyAgreement => ("KeyAgreement", KeyAgreementSpi),
        ExemptionMechanism => ("ExemptionMechanism", ExemptionMechanismSpi),
        _ => unreachable!(),
    };
    let provider = if mode == 0 { 1 } else { 2 };
    let service = provider + 1;
    let providers = service + 1;
    let index = providers + 1;
    nonnull(0, l, c);
    if mode == 0 {
        let storage = l.classes.load("[Ljava/security/Provider;")?;
        c.extend([
            Call(static_call(
                id,
                Builtin::SecurityDomain(Security::Security),
                "getProviders",
                "()[Ljava/security/Provider;",
                l,
            )?),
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
    } else {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [1, provider, service], concat, l, c)?;
    }
    let missing = Builtin::Crypto(NoAlgorithm);
    c.extend([
        LocalGet(provider),
        literal(kind, l),
        LocalGet(0),
        Call(virtual_call(
            PROVIDER,
            "getService",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
            l,
        )?),
        LocalTee(service),
        RefIsNull,
    ]);
    if mode == 0 {
        c.push(BrIf(0));
    } else {
        fail_if(missing, l, c);
    }
    c.extend([
        LocalGet(service),
        RefNull(NULL_REF),
        Call(virtual_call(
            Builtin::SecurityDomain(Security::ProviderService),
            "newInstance",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Crypto(spi)),
        )),
        I32Eqz,
    ]);
    if mode == 0 {
        c.push(BrIf(0));
    } else {
        fail_if(missing, l, c);
    }
    c.extend([LocalGet(0), LocalGet(provider), LocalGet(service)]);
    if owner == ExemptionMechanism {
        c.extend([RefNull(NULL_REF), I32Const(0)]);
    }
    c.push(StructNew(instance(owner, l)));
    if mode == 0 {
        c.extend([Return, End, End]);
        throw(missing, l, c);
        return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]);
    }
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn agreement<R: Read + Seek>(
    name: &str,
    desc: &str,
    implicit: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let count = match desc {
        SPEC_RANDOM => 3,
        WITH_RANDOM | PHASE | "([BI)I" => 2,
        SECRET => 1,
        "()[B" => 0,
        _ => unreachable!(),
    };
    if implicit {
        new_rng(id, count, l, c)?;
        c.push(Drop);
    }
    field(id, ENGINE, 0, c);
    c.extend((1..=count).map(LocalGet));
    c.push(Call(virtual_call_from(
        id,
        Builtin::Crypto(KeyAgreementSpi),
        name,
        desc,
        l,
    )?));
    Ok(if implicit { vec![PAYLOAD] } else { vec![] })
}

pub(super) fn exemption<R: Read + Seek>(
    op: Op,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    const STORED: u32 = 3;
    const STATE: u32 = 4;
    const SPI: Builtin = Builtin::Crypto(ExemptionMechanismSpi);
    match op {
        Op::ExemptionInit(desc) => {
            // A failed initialization invalidates the previous blob and key.
            set_field(id, STATE, [I32Const(0)], c);
            set_field(id, STORED, [LocalGet(1)], c);
            field(id, ENGINE, 0, c);
            c.push(LocalGet(1));
            if desc != KEY {
                c.push(LocalGet(2));
            }
            c.push(Call(virtual_call_from(id, SPI, "engineInit", desc, l)?));
            set_field(id, STATE, [I32Const(1)], c);
        }
        Op::Allowed => {
            field(id, STATE, 0, c);
            c.extend([
                I32Const(2),
                I32Ne,
                LocalGet(1),
                RefIsNull,
                I32Or,
                If(E),
                I32Const(0),
                Return,
                End,
            ]);
            field(id, STORED, 0, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
            ]);
        }
        Op::OutputSize | Op::Blob(_) => {
            field(id, STATE, 0, c);
            c.push(I32Eqz);
            fail_if(Builtin::IllegalStateException, l, c);
            if let Op::Blob(argc) = op {
                field(id, ENGINE, 0, c);
                c.extend((1..=argc).map(LocalGet));
                if argc == 1 {
                    c.push(I32Const(0));
                }
                let desc = if argc == 0 { "()[B" } else { "([BI)I" };
                c.push(Call(virtual_call_from(
                    id,
                    SPI,
                    "engineGenExemptionBlob",
                    desc,
                    l,
                )?));
                set_field(id, STATE, [I32Const(2)], c);
            } else {
                c.extend([LocalGet(1), I32Const(0), I32LtS]);
                fail_if(Builtin::IllegalArgumentException, l, c);
                field(id, ENGINE, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call_from(
                        id,
                        SPI,
                        "engineGetOutputSize",
                        "(I)I",
                        l,
                    )?),
                ]);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

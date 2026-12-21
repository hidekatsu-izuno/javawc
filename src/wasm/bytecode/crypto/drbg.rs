//! Immutable Java DRBG request parameters. Byte arrays are copied in both directions.
use super::*;
use crate::wasm::bytecode::{concat::word, instant::static_call, streams};
use W::*;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Values,
    ValueOf,
    Factory(Class),
    Read(u32),
    Bytes(u32),
    Capability(bool),
    Name,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (DrbgParameters, "instantiation", "(ILjava/security/DrbgParameters$Capability;[B)Ljava/security/DrbgParameters$Instantiation;") => Self::Factory(DrbgInstantiation),
        (DrbgParameters, "nextBytes", "(IZ[B)Ljava/security/DrbgParameters$NextBytes;") => Self::Factory(DrbgNextBytes),
        (DrbgParameters, "reseed", "(Z[B)Ljava/security/DrbgParameters$Reseed;") => Self::Factory(DrbgReseed),
        (DrbgCapability, "values", "()[Ljava/security/DrbgParameters$Capability;") => Self::Values,
        (DrbgCapability, "valueOf", "(Ljava/lang/String;)Ljava/security/DrbgParameters$Capability;") => Self::ValueOf,
        (DrbgCapability, "supportsPredictionResistance", "()Z") => Self::Capability(true),
        (DrbgCapability, "supportsReseeding", "()Z") => Self::Capability(false),
        (DrbgCapability, "toString", "()Ljava/lang/String;") => Self::Name,
        (DrbgInstantiation | DrbgNextBytes, "getStrength", "()I") => Self::Read(0),
        (DrbgInstantiation, "getCapability", "()Ljava/security/DrbgParameters$Capability;") => Self::Read(1),
        (DrbgInstantiation, "getPersonalizationString", "()[B") => Self::Bytes(2),
        (DrbgInstantiation, "toString", "()Ljava/lang/String;") => Self::Text,
        (DrbgNextBytes, "getPredictionResistance", "()Z") => Self::Read(1),
        (DrbgNextBytes, "getAdditionalInput", "()[B") => Self::Bytes(2),
        (DrbgReseed, "getPredictionResistance", "()Z") => Self::Read(0),
        (DrbgReseed, "getAdditionalInput", "()[B") => Self::Bytes(1),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Values => {
                crate::wasm::bytecode::enums::values(Builtin::Crypto(DrbgCapability), linker, code)?
            }
            Self::ValueOf => crate::wasm::bytecode::enums::value_of(
                Builtin::Crypto(DrbgCapability),
                linker,
                code,
            ),
            Self::Factory(kind) => {
                if kind == DrbgInstantiation {
                    nonnull(1, linker, code);
                }
                let source = if kind == DrbgReseed {
                    1
                } else {
                    code.extend([LocalGet(0), I32Const(-1), I32LtS]);
                    fail_if(Builtin::IllegalArgumentException, linker, code);
                    2
                };
                clone_array(
                    linker.classes.load("[B")?,
                    source,
                    source + 1,
                    source + 2,
                    true,
                    code,
                );
                code.extend((0..source).map(LocalGet));
                code.extend([
                    LocalGet(source + 1),
                    StructNew(linker.builtin_instance(Builtin::Crypto(kind))),
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Read(slot) => field(class, slot, 0, code),
            Self::Bytes(slot) => {
                field(class, slot, 0, code);
                code.push(LocalSet(1));
                clone_array(linker.classes.load("[B")?, 1, 2, 3, true, code);
                code.push(LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Capability(prediction) => {
                code.extend([
                    LocalGet(0),
                    Call(virtual_call(Builtin::Enum, "ordinal", "()I", linker)?),
                    I32Const(if prediction { 1 } else { 2 }),
                    I32LtU,
                ]);
            }
            Self::Name => {
                let ordinal = virtual_call(Builtin::Enum, "ordinal", "()I", linker)?;
                code.extend([
                    LocalGet(0),
                    Call(ordinal),
                    I32Eqz,
                    If(BlockType::Result(PAYLOAD)),
                    Call(word("pr_and_reseed", linker)),
                    Else,
                    LocalGet(0),
                    Call(ordinal),
                    I32Const(1),
                    I32Eq,
                    If(BlockType::Result(PAYLOAD)),
                    Call(word("reseed_only", linker)),
                    Else,
                    Call(word("none", linker)),
                    End,
                    End,
                ]);
            }
            Self::Text => {
                let decimal = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                let comma = word(",", linker);
                field(class, 0, 0, code);
                code.extend([Call(decimal), Call(comma)]);
                field(class, 1, 0, code);
                code.extend([
                    Call(virtual_call(
                        Builtin::Crypto(DrbgCapability),
                        "toString",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                    Call(comma),
                ]);
                field(class, 2, 0, code);
                code.extend([
                    Call(static_call(
                        class,
                        Builtin::Streams(streams::Class::Arrays),
                        "toString",
                        "([B)Ljava/lang/String;",
                        linker,
                    )?),
                    Call(linker.concatenate_strings(5)),
                ]);
            }
        }
        Ok(vec![])
    }
}

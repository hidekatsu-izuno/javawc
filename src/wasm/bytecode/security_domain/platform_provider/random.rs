//! Built-in SUN random number services using the guest SecureRandom implementations.

use super::*;
use crate::java::classfile::{PROTECTED, PUBLIC, SYNCHRONIZED};
use crate::wasm::bytecode::{crypto, documents::field};

const RANDOM: Builtin = Builtin::Crypto(crypto::Class::SecureRandom);
const DEFAULT_FACTORY: &str = "(Ljava/lang/String;)Ljava/security/SecureRandom;";
const PARAMETERS: &str = "(Ljava/security/SecureRandomParameters;)V";
const BYTES: &str = "([B)V";
const GENERATE: &str = "(I)[B";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    SetSeed,
    NextBytes,
    GenerateSeed,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Class::SunSha1Prng | Class::SunNativePrng, "<init>", "()V") => Self::Init(false),
        (Class::SunNativePrng, "<init>", PARAMETERS) => Self::Init(true),
        (Class::SunSha1Prng | Class::SunNativePrng, "engineSetSeed", BYTES) => Self::SetSeed,
        (Class::SunSha1Prng | Class::SunNativePrng, "engineNextBytes", BYTES) => Self::NextBytes,
        (Class::SunSha1Prng | Class::SunNativePrng, "engineGenerateSeed", GENERATE) => Self::GenerateSeed,
    }

    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode) fn access(self, owner: Class) -> u16 {
        if matches!(self, Self::Init(_)) {
            PUBLIC
        } else if owner == Class::SunSha1Prng {
            PUBLIC
                | if matches!(self, Self::GenerateSeed) {
                    0
                } else {
                    SYNCHRONIZED
                }
        } else {
            PROTECTED
        }
    }

    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        if matches!(self, Self::Init(true)) {
            9
        } else {
            8
        }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let operation = match self {
            Self::Init(parameters) => {
                if parameters {
                    let class_text =
                        virtual_call(Builtin::Class, "toString", "()Ljava/lang/String;", linker)?;
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::Call(word("Unsupported params: ", linker)),
                        W::LocalGet(1),
                        W::Call(linker.object_class_function()),
                        W::Call(class_text),
                        W::Call(linker.concatenate_strings(2)),
                        W::LocalSet(1),
                    ]);
                    crate::wasm::bytecode::exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::LocalGet(1),
                        code,
                    );
                    code.push(W::End);
                }
                let algorithm = if owner == Class::SunSha1Prng {
                    "SHA1PRNG"
                } else {
                    "NativePRNG"
                };
                code.extend([
                    W::LocalGet(0),
                    wasm_encoder::Instruction::RefCastNonNull(wasm_encoder::HeapType::Concrete(
                        class,
                    )),
                    W::Call(word(algorithm, linker)),
                    W::Call(static_call(
                        class,
                        RANDOM,
                        "getInstance",
                        DEFAULT_FACTORY,
                        linker,
                    )?),
                    super::super::permission::set(class, 0),
                ]);
                return Ok(());
            }
            Self::SetSeed => ("setSeed", BYTES),
            Self::NextBytes => ("nextBytes", BYTES),
            Self::GenerateSeed => ("generateSeed", GENERATE),
        };
        field(class, 0, 0, code);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(RANDOM, operation.0, operation.1, linker)?),
        ]);
        Ok(())
    }
}

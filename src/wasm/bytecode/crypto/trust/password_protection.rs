//! Java's mutable password protection argument and destruction contract.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, instant::static_call, streams};

const PASSWORD: u32 = 0;
const ALGORITHM: u32 = 1;
const PARAMETERS: u32 = 2;
const DESTROYED: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Operation {
    Construct(bool),
    Field(u32),
    Password,
    Destroy(bool),
    IsDestroyed(bool),
}

impl Operation {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::crypto) fn] class, name, descriptor => Self;
        (PasswordProtection, "<init>", "([C)V") => Self::Construct(false),
        (PasswordProtection, "<init>", "([CLjava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Construct(true),
        (PasswordProtection, "getProtectionAlgorithm", STRING) => Self::Field(ALGORITHM),
        (PasswordProtection, "getProtectionParameters", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Field(PARAMETERS),
        (PasswordProtection, "getPassword", "()[C") => Self::Password,
        (Destroyable, "destroy", "()V") => Self::Destroy(false),
        (Destroyable, "isDestroyed", "()Z") => Self::IsDestroyed(false),
        (PasswordProtection, "destroy", "()V") => Self::Destroy(true),
        (PasswordProtection, "isDestroyed", "()Z") => Self::IsDestroyed(true),
    }

    pub(in crate::wasm::bytecode::crypto) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Password | Self::Destroy(true) | Self::IsDestroyed(true) => {
                    crate::java::classfile::SYNCHRONIZED
                }
                _ => 0,
            }
    }

    pub(in crate::wasm::bytecode::crypto) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Construct(full) => {
                if full {
                    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        literal("invalid null input", linker),
                        code,
                    );
                    code.push(W::End);
                }
                set_field(
                    class,
                    PASSWORD,
                    [
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        NULL.clone(),
                        W::Else,
                        W::LocalGet(1),
                        W::Call(linker.array_helper(ArrayHelper::Clone)),
                        W::End,
                    ],
                    code,
                );
                if full {
                    set_field(class, ALGORITHM, [W::LocalGet(2)], code);
                    set_field(class, PARAMETERS, [W::LocalGet(3)], code);
                }
            }
            Self::Field(index) => field(class, index, 0, code),
            Self::Password => {
                field(class, DESTROYED, 0, code);
                code.push(W::If(BlockType::Empty));
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalStateException),
                    literal("password has been cleared", linker),
                    code,
                );
                code.push(W::End);
                field(class, PASSWORD, 0, code);
            }
            Self::Destroy(true) => {
                let fill = static_call(
                    class,
                    Builtin::Streams(streams::Class::Arrays),
                    "fill",
                    "([CC)V",
                    linker,
                )?;
                set_field(class, DESTROYED, [W::I32Const(1)], code);
                field(class, PASSWORD, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, PASSWORD, 0, code);
                code.extend([W::I32Const(32), W::Call(fill), W::End]);
            }
            Self::Destroy(false) => code.extend(exceptions::throw_new(
                linker.exception(Builtin::Crypto(DestroyFailed)),
            )),
            Self::IsDestroyed(true) => field(class, DESTROYED, 0, code),
            Self::IsDestroyed(false) => code.push(W::I32Const(0)),
        }
        Ok(())
    }
}

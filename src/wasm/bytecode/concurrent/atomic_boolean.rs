//! AtomicBoolean operations over one WasmGC field.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, PUBLIC},
    wasm::bytecode::{concat, link::Linker},
};

use super::{cast, get, set};

const VALUE: u32 = 0;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Initialize,
    Read,
    Write,
    CompareAndSet,
    WeakCompareAndSet,
    CompareAndExchange,
    Exchange,
    Text,
}

impl Method {
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Initialize | Self::WeakCompareAndSet | Self::Text => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        match self {
            Self::Read => code.extend(get(class, VALUE, 0)),
            Self::Initialize | Self::Write => write(class, 1, code),
            Self::Exchange => {
                code.extend(get(class, VALUE, 0));
                write(class, 1, code);
            }
            Self::CompareAndSet | Self::WeakCompareAndSet | Self::CompareAndExchange => {
                // The witness read and conditional write have no call or
                // suspension point in the owning WasmGC store.
                const WITNESS: u32 = 3;
                let return_witness = matches!(self, Self::CompareAndExchange);
                code.extend(get(class, VALUE, 0));
                if return_witness {
                    code.push(W::LocalTee(WITNESS));
                }
                code.extend([W::LocalGet(1), W::I32Const(0), W::I32Ne, W::I32Eq]);
                if return_witness {
                    code.push(W::If(BlockType::Empty));
                    write(class, 2, code);
                    code.extend([W::End, W::LocalGet(WITNESS)]);
                    return vec![ValType::I32];
                } else {
                    code.push(W::If(BlockType::Result(ValType::I32)));
                    write(class, 2, code);
                    code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
                }
            }
            Self::Text => {
                code.extend(get(class, VALUE, 0));
                code.push(W::LocalSet(1));
                concat::boolean_string(1, linker, code);
                return vec![ValType::I32];
            }
        }
        Vec::new()
    }
}

fn write(class: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(value),
        W::I32Const(0),
        W::I32Ne,
        set(class, VALUE),
    ]);
}

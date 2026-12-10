//! ServletContext's startup session-tracking configuration and detached EnumSet results.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::servlet_context_settings as abi,
    bytecode::{
        collections::{self, Class as Collection},
        documents::{nonnull, throw, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{
    Class, context_settings,
    emit::{cast, get, set},
};

pub(super) const MODES: u32 = 9;
pub(in crate::wasm::bytecode) const CONSTANTS: &[&str] = &["COOKIE", "URL", "SSL"];
const ENUM: Builtin = Builtin::Servlet(Class::SessionTrackingMode);
const ENUM_ORDINAL: u32 = 1;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Get(bool),
    Set,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Get(effective) => {
                if effective {
                    code.extend(get(class, MODES, 0));
                } else {
                    code.push(W::I32Const(abi::DEFAULT_TRACKING));
                }
                code.push(W::LocalSet(1));
                collections::from_ordinal_bits(ENUM, 1, linker, code)?;
                Ok(vec![ValType::I32])
            }
            Self::Set => {
                configure(class, linker, code)?;
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
            }
        }
    }
}

fn configure<R: Read + Seek>(
    context: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ITERATOR: u32 = 2;
    const MODE: u32 = 3;
    const MASK: u32 = 4;
    const ORDINAL: u32 = 5;
    let enum_class = linker.classes.load_builtin(ENUM);
    let iterator = Builtin::Collections(Collection::Iterator);
    let get_iterator = virtual_call(
        Builtin::Collections(Collection::Set),
        "iterator",
        "()Ljava/util/Iterator;",
        linker,
    )?;
    let has_next = virtual_call(iterator, "hasNext", "()Z", linker)?;
    let next = virtual_call(iterator, "next", "()Ljava/lang/Object;", linker)?;

    context_settings::check_starting(linker, code);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(get_iterator),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
    ]);
    linker.checked_cast(enum_class, MODE, code);
    code.push(W::LocalSet(MODE));
    nonnull(MODE, linker, code);
    code.extend(get(enum_class, ENUM_ORDINAL, MODE));
    code.extend([
        W::LocalTee(ORDINAL),
        W::I32Const(2),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    // SSL is never available on the cleartext server, alone or in combination.
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(MASK),
        W::I32Const(1),
        W::LocalGet(ORDINAL),
        W::I32Shl,
        W::I32Or,
        W::LocalSet(MASK),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(abi::SESSION_TRACKING_MODES),
        W::LocalGet(MASK),
    ]);
    context_settings::configure_after_arguments(linker, code);
    code.extend([
        W::LocalGet(0),
        cast(context),
        W::LocalGet(MASK),
        set(context, MODES),
    ]);
    Ok(())
}

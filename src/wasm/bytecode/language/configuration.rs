//! Resolved modules in the boot configuration and application-defined graphs.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::{field, nonnull},
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

use super::layer::{cached, factory, set_of};

const NAME: u32 = 0;
const CONFIGURATION: u32 = 1;
const ID: u32 = 2;
const READS: u32 = 3;
pub(super) const REFERENCE: u32 = 4;

pub(in crate::wasm::bytecode) const RESOLVED_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

// Boot modules materialize their cached metadata lazily. Child configurations
// retain the exact reference supplied by the finder, including any overrides.
fn reference<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, REFERENCE, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    field(class, ID, 0, code);
    code.extend([
        W::Call(linker.module_metadata(super::module_metadata::Kind::Reference)),
        W::Else,
    ]);
    field(class, REFERENCE, 0, code);
    code.push(W::End);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Name,
    Configuration,
    Reads,
    Reference,
    ToString,
    Equals,
    Hash,
}

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(0, linker, code);
        match self {
            Self::Name => field(class, NAME, 0, code),
            Self::Configuration => field(class, CONFIGURATION, 0, code),
            Self::Reads => return cached(class, READS, code, |code| reads(class, linker, code)),
            Self::Reference => reference(class, linker, code),
            Self::Equals => {
                // Boot references are unique per ID. Child modules share ID 0
                // and compare the references within the same configuration.
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for slot in [CONFIGURATION, ID] {
                    field(class, slot, 0, code);
                    field(class, slot, 1, code);
                    code.push(if slot == ID { W::I32Eq } else { W::RefEq });
                }
                code.extend([W::I32And, W::If(BlockType::Result(ValType::I32))]);
                field(class, REFERENCE, 0, code);
                field(class, REFERENCE, 1, code);
                code.extend([
                    W::Call(factory(
                        Builtin::Objects,
                        "equals",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Hash => {
                let hash = factory(
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    linker,
                )?;
                field(class, CONFIGURATION, 0, code);
                code.push(W::Call(hash));
                reference(class, linker, code);
                code.extend([W::Call(hash), W::I32Xor]);
            }
            Self::ToString => {
                let identity = factory(
                    Builtin::System,
                    "identityHashCode",
                    "(Ljava/lang/Object;)I",
                    linker,
                )?;
                let decimal = factory(
                    Builtin::Wrapper(Primitive::Int),
                    "toString",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                field(class, CONFIGURATION, 0, code);
                code.extend([
                    W::Call(identity),
                    W::Call(decimal),
                    W::Call(concat::word("/", linker)),
                ]);
                field(class, NAME, 0, code);
                code.push(W::Call(linker.concatenate_strings(3)));
            }
        }
        Ok(Vec::new())
    }
}

fn reads<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let names: Vec<_> = linker
        .classes
        .boot_module_names()
        .map(str::to_owned)
        .collect();
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    for name in &names {
        let mut targets: Vec<_> = linker
            .classes
            .resolved_reads(name)
            .map(str::to_owned)
            .collect();
        if targets.is_empty() {
            continue;
        }
        targets.sort_unstable();
        let members: Vec<_> = targets
            .iter()
            .map(|name| linker.resolved_module(name))
            .collect();
        field(class, ID, 0, code);
        code.extend([
            W::I32Const(linker.classes.module_id(name)),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        set_of(members.into_iter().map(W::Call), linker, code)?;
        code.extend([W::Br(1), W::End]);
    }
    set_of(std::iter::empty(), linker, code)?;
    code.push(W::End);
    Ok(())
}

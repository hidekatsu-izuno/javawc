use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, STATIC, SYNTHETIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            documents::{field, nonnull, nonnull_with},
            exceptions::{self, Builtin, PAYLOAD},
            http,
            link::{Linker, NULL_REF},
            resource::optional_chars,
            standard,
        },
    },
};

use super::{Class, factory};

const VERSION: Builtin = Builtin::Language(Class::ModuleVersion);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum VersionMethod {
    Parse,
    Compare,
    CompareBridge,
    Equals,
    Hash,
    ToString,
}

impl VersionMethod {
    pub fn flags(self) -> u16 {
        match self {
            Self::Parse => STATIC,
            Self::CompareBridge => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Parse) {
            nonnull_with(0, Builtin::IllegalArgumentException, linker, code);
            let chars = linker.classes.load("[C")?;
            let string = linker.runtime_string();
            code.extend(standard::text(0, string, chars));
            code.extend([
                W::Call(linker.import(Import::IsModuleVersion)),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalArgumentException),
            ));
            code.extend([
                W::End,
                W::LocalGet(0),
                W::StructNew(linker.builtin_instance(VERSION)),
            ]);
            return Ok(Vec::new());
        }
        nonnull(0, linker, code);
        match self {
            Self::ToString => field(class, 0, 0, code),
            Self::Hash => {
                field(class, 0, 0, code);
                hash(linker, code)?;
            }
            Self::Compare | Self::CompareBridge | Self::Equals => {
                check_other(class, matches!(self, Self::Equals), linker, code);
                compare(class, 0, 2, linker, code)?;
                if matches!(self, Self::Equals) {
                    code.push(W::I32Eqz);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Parse => unreachable!(),
        }
        Ok(Vec::new())
    }
}

pub(super) fn check_other<R: Read + Seek>(
    class: u32,
    equals: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if !equals {
        nonnull(1, linker, code);
    }
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if equals {
        code.extend([W::I32Const(0), W::Return]);
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
    }
    code.push(W::End);
}

pub(super) fn hash<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend(standard::backing(linker.runtime_string(), chars));
    code.push(W::Call(linker.import(Import::HashModuleVersion)));
    Ok(())
}

pub(super) fn compare<R: Read + Seek>(
    class: u32,
    slot: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    for receiver in [0, 1] {
        field(class, slot, receiver, code);
        code.push(W::LocalSet(temp));
        optional_chars(temp, string, chars, code);
    }
    code.push(W::Call(linker.import(Import::CompareModuleVersions)));
    Ok(())
}

pub(super) fn optional<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    field(class, slot, 0, code);
    code.extend([W::LocalSet(1), W::Block(BlockType::Result(PAYLOAD))]);
    optional_chars(1, string, chars, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Br(1),
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::IsModuleVersion)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, slot, 0, code);
    code.extend([
        W::StructNew(linker.builtin_instance(VERSION)),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
    ]);
    code.push(W::Call(factory(
        Builtin::Http(http::Class::Optional),
        "ofNullable",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )?));
    Ok(vec![PAYLOAD])
}

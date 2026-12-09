//! String case conversion and comparisons over the archive UTF-16 ABI.

use super::*;
use crate::wasm::{
    archive_runtime::string_case as abi,
    bytecode::{collections::Class as Collection, documents::nonnull},
};

pub(super) fn change<R: Read + Seek>(
    string: u32,
    chars: u32,
    upper: bool,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = Builtin::Collections(Collection::Locale);
    let locale_type = linker.classes.load_builtin(locale);
    if explicit {
        nonnull(1, linker, code);
    }
    code.extend(text(0, string, chars));
    if explicit {
        code.push(W::LocalGet(1));
    } else {
        let default = linker.call(
            string,
            &MethodRef {
                class: locale.name().into(),
                name: "getDefault".into(),
                descriptor: "()Ljava/util/Locale;".into(),
            },
            false,
        )?;
        code.push(W::Call(default));
    }
    let result = if explicit { 2 } else { 1 };
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(locale_type)),
        W::I32Const(i32::from(upper)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ChangeStringCase)),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(result),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Comparison {
    Equals,
    Compare,
    Region(bool),
}

impl Comparison {
    pub(super) fn emit<R: Read + Seek>(
        self,
        string: u32,
        chars: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let other = match self {
            Self::Equals | Self::Compare => 1,
            Self::Region(false) => 2,
            Self::Region(true) => 3,
        };
        if matches!(self, Self::Equals) {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(other),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(other),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        } else if let Self::Region(flag) = self {
            check_region_receiver(string, chars, other, flag, linker, code);
        } else {
            nonnull(other, linker, code);
        }
        code.extend(text(0, string, chars));
        code.extend(text(other, string, chars));
        if let Self::Region(_) = self {
            code.extend([
                W::LocalGet(other - 1),
                W::LocalGet(other + 1),
                W::LocalGet(other + 2),
            ]);
        } else {
            code.extend([W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
        }
        code.push(W::I32Const(i32::from(linker.classes.target_release())));
        match self {
            Self::Equals => code.push(W::I32Const(abi::EQUALS)),
            Self::Compare => code.push(W::I32Const(abi::COMPARE)),
            Self::Region(false) => code.push(W::I32Const(abi::REGION_EXACT)),
            Self::Region(true) => code.extend([
                W::I32Const(abi::REGION_FOLD),
                W::I32Const(abi::REGION_EXACT),
                W::LocalGet(1),
                W::Select,
            ]),
        }
        code.push(W::Call(linker.import(Import::CompareStringCase)));
    }
}

fn check_region_receiver<R: Read + Seek>(
    string: u32,
    chars: u32,
    other: u32,
    flag: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    code.extend([W::LocalGet(other), W::RefIsNull, W::If(BlockType::Empty)]);
    if release >= 21 || (release >= 11 && flag) {
        let conditional = release < 21;
        if conditional {
            code.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
        }
        code.extend([
            W::LocalGet(other - 1),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(other + 1),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(other - 1),
            W::I64ExtendI32S,
            W::LocalGet(other + 2),
            W::I64ExtendI32S,
            W::I64Add,
        ]);
        code.extend(text(0, string, chars));
        code.extend([
            W::ArrayLen,
            W::I64ExtendI32U,
            W::I64GtS,
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        if conditional {
            code.push(W::End);
        }
    }
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
}

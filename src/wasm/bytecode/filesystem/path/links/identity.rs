//! Compare filesystem identities and test Unix file names through their provider.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::super::{Layout, directory, system::EXTERN};
use crate::wasm::{
    archive_runtime::{
        Import,
        filesystem::{attribute, basic},
    },
    bytecode::{
        concat,
        documents::nonnull,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

pub(super) fn same_file<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIRST: u32 = 1;
    const SECOND: u32 = 2;
    const FIRST_HANDLE: u32 = 3;
    const SECOND_HANDLE: u32 = 4;
    const STATUS: u32 = 5;
    const FAILURE: u32 = 6;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, FIRST, linker, code);
    nonnull(SECOND, linker, code);
    code.extend([
        W::LocalGet(SECOND),
        W::RefTestNonNull(HeapType::Concrete(layout.path)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    layout.path_units(FIRST, code);
    layout.path_units(SECOND, code);
    code.extend([
        W::Call(linker.import(Import::CompareFilePaths)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    let open = linker.import(Import::FileBasicOpen);
    for (path, handle) in [(FIRST, FIRST_HANDLE), (SECOND, SECOND_HANDLE)] {
        layout.path_units(path, code);
        code.extend([
            W::I32Const(1),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(open),
            W::LocalSet(STATUS),
            W::LocalSet(handle),
        ]);
        directory::path_errors(&layout, path, STATUS, FAILURE, linker, code)?;
    }
    let number = linker.import(Import::FileBasicNumber);
    for property in [basic::DEVICE, basic::INODE] {
        for handle in [FIRST_HANDLE, SECOND_HANDLE] {
            code.extend([
                W::LocalGet(handle),
                W::RefAsNonNull,
                W::I32Const(property),
                W::Call(number),
            ]);
        }
        code.push(W::I64Eq);
    }
    code.push(W::I32And);
    Ok(vec![EXTERN, EXTERN, ValType::I32, PAYLOAD])
}

pub(super) fn hidden<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATH: u32 = 1;
    let layout = Layout::new(linker)?;
    directory::check_wasi_path(&layout, PATH, linker, code);
    let release = linker.classes.target_release();
    if release <= 11 {
        layout.path_units(PATH, code);
        code.extend([W::ArrayLen, W::I32Eqz, W::If(BlockType::Empty)]);
        let message = if release == 8 {
            "0"
        } else {
            "Index 0 out of bounds for length 0"
        };
        let exception = linker.exception(Builtin::ArrayIndexOutOfBoundsException);
        exceptions::throw_new_with_message(exception, W::Call(concat::word(message, linker)), code);
        code.push(W::End);
    }
    layout.path_units(PATH, code);
    code.extend([
        W::I32Const(attribute::IS_HIDDEN),
        W::I32Const(i32::from(release)),
        W::Call(linker.import(Import::FileAttribute)),
        W::I32WrapI64,
    ]);
    Ok(Vec::new())
}

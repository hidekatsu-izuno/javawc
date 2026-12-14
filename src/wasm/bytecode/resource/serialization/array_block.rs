//! Bounded object-stream blocks for exact, in-memory streams.
use super::*;
use crate::wasm::archive_runtime::Import;

const BLOCK_BYTES: i32 = 1024;

pub(in crate::wasm::bytecode::resource) struct Block {
    pub heap: u32,
    pub array: u32,
    pub length: u32,
    pub index: u32,
    pub scratch: u32,
    pub count: u32,
    pub tag: u8,
}

impl Block {
    fn shift(&self) -> i32 {
        match self.tag {
            b'Z' => 0,
            b'C' | b'S' => 1,
            b'I' | b'F' => 2,
            b'J' | b'D' => 3,
            _ => unreachable!("byte arrays have a direct copy"),
        }
    }

    // The caller pushes the underlying stream. Br(0) resumes scalar I/O.
    pub fn guard<R: Read + Seek>(
        &self,
        target: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalSet(self.scratch),
            W::Block(BlockType::Empty),
            W::LocalGet(self.length),
            W::I32Const(BLOCK_BYTES >> self.shift()),
            W::I32LtU,
            W::BrIf(0),
            W::Call(linker.single_threaded_scan()),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(self.scratch),
            W::Call(linker.object_class_function()),
            W::Call(linker.class_mirror(target).1),
            W::RefEq,
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }

    pub fn require_available<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        // A truncated stream must publish exactly the same partial array.
        code.extend([
            W::LocalGet(self.scratch),
            W::Call(virtual_call(
                Builtin::ByteArrayInputStream,
                "available",
                "()I",
                linker,
            )?),
            W::I32Const(self.shift()),
            W::I32ShrS,
            W::LocalGet(self.length),
            W::I32LtS,
            W::BrIf(0),
        ]);
        Ok(())
    }

    pub fn transfer<R: Read + Seek>(
        &self,
        encode: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
        io: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
    ) -> Result<()> {
        let bytes = linker.classes.load("[B")?;
        let limit = BLOCK_BYTES >> self.shift();
        let import = if encode {
            Import::EncodeObjectArrayBlock
        } else {
            Import::DecodeObjectArrayBlock
        };
        let convert = [
            W::LocalGet(self.array),
            cast(self.heap),
            W::LocalGet(self.index),
            W::LocalGet(self.count),
            W::LocalGet(self.scratch),
            cast(bytes),
            W::Call(linker.import(import)),
        ];
        code.extend([
            W::I32Const(BLOCK_BYTES),
            W::ArrayNewDefault(bytes),
            W::LocalSet(self.scratch),
            W::Loop(BlockType::Empty),
            W::LocalGet(self.length),
            W::LocalGet(self.index),
            W::I32Sub,
            W::LocalTee(self.count),
            W::I32Const(limit),
            W::LocalGet(self.count),
            W::I32Const(limit),
            W::I32LtU,
            W::Select,
            W::LocalSet(self.count),
        ]);
        if encode {
            code.extend(convert.clone());
        }
        io(linker, code)?;
        if !encode {
            code.extend(convert);
        }
        code.extend([
            W::LocalGet(self.index),
            W::LocalGet(self.count),
            W::I32Add,
            W::LocalTee(self.index),
            W::LocalGet(self.length),
            W::I32LtU,
            W::BrIf(0),
            W::End,
        ]);
        if !encode {
            code.push(W::LocalGet(self.array));
        }
        code.extend([W::Return, W::End]);
        Ok(())
    }

    pub fn range(&self) -> [W<'static>; 5] {
        [
            W::LocalGet(self.scratch),
            W::I32Const(0),
            W::LocalGet(self.count),
            W::I32Const(self.shift()),
            W::I32Shl,
        ]
    }
}

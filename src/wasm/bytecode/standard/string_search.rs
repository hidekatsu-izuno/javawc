//! Code point and substring searches over Java's UTF-16 code units.

use super::*;
use crate::wasm::bytecode::{documents::nonnull, exceptions::TAG, link::NULL_REF};

#[derive(Clone, Copy)]
pub(super) enum Start {
    Unspecified,
    Offset,
    Range,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Search {
    pub(super) start: Start,
    substring: bool,
    backwards: bool,
}

impl Search {
    pub(super) const fn new(substring: bool, backwards: bool, start: Start) -> Self {
        Self {
            start,
            substring,
            backwards,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        string: u32,
        chars: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> [ValType; 8] {
        self.emit_on([string, chars], linker, code, |haystack, length, code| {
            code.extend(text(0, string, chars));
            code.extend([
                W::LocalTee(haystack),
                W::RefCastNonNull(HeapType::Concrete(chars)),
                W::ArrayLen,
                W::LocalSet(length),
            ]);
        })
    }

    pub(in crate::wasm::bytecode) fn substring(backwards: bool, offset: bool) -> Self {
        Self::new(
            true,
            backwards,
            if offset {
                Start::Offset
            } else {
                Start::Unspecified
            },
        )
    }

    pub(in crate::wasm::bytecode) fn emit_on<R: Read + Seek>(
        self,
        [string, chars]: [u32; 2],
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
        load_haystack: impl FnOnce(u32, u32, &mut Vec<W<'static>>),
    ) -> [ValType; 8] {
        let first = match self.start {
            Start::Unspecified => 2,
            Start::Offset => 3,
            Start::Range => 4,
        };
        let (haystack, needle, length, end, cursor, width, component, tail) = (
            first,
            first + 1,
            first + 2,
            first + 3,
            first + 4,
            first + 5,
            first + 6,
            first + 7,
        );
        let cast = W::RefCastNonNull(HeapType::Concrete(chars));
        if self.substring {
            nonnull(1, linker, code);
            code.extend(text(1, string, chars));
            code.extend([
                W::LocalSet(needle),
                W::LocalGet(needle),
                cast.clone(),
                W::ArrayLen,
                W::LocalSet(width),
            ]);
        } else {
            code.extend([W::I32Const(1), W::LocalSet(width)]);
        }
        load_haystack(haystack, length, code);
        if matches!(self.start, Start::Range) {
            check_range(string, chars, length, needle, linker, code);
            code.extend([
                W::LocalGet(3),
                W::LocalSet(end),
                W::LocalGet(2),
                W::LocalSet(cursor),
            ]);
        } else {
            code.extend([W::LocalGet(length), W::LocalSet(end)]);
            match (self.backwards, self.start) {
                (true, Start::Offset) => code.push(W::LocalGet(2)),
                (true, _) => code.push(W::LocalGet(length)),
                (false, Start::Offset) => code.extend([
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::I32GtS,
                    W::Select,
                ]),
                (false, _) => code.push(W::I32Const(0)),
            }
            code.push(W::LocalSet(cursor));
        }
        if !self.substring {
            code.extend([
                W::LocalGet(1),
                W::I32Const(0x10ffff),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::I32Const(-1),
                W::Return,
                W::End,
            ]);
            code.extend([
                W::LocalGet(1),
                W::LocalSet(component),
                W::LocalGet(1),
                W::I32Const(0xffff),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            code.extend([
                W::LocalGet(1),
                W::I32Const(0x10000),
                W::I32Sub,
                W::LocalSet(1),
                W::LocalGet(1),
                W::I32Const(10),
                W::I32ShrU,
                W::I32Const(0xd800),
                W::I32Add,
                W::LocalSet(component),
                W::LocalGet(1),
                W::I32Const(0x3ff),
                W::I32And,
                W::I32Const(0xdc00),
                W::I32Add,
                W::LocalSet(tail),
                W::I32Const(2),
                W::LocalSet(width),
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(end),
            W::LocalGet(width),
            W::I32Sub,
            W::LocalSet(end),
        ]);
        if self.backwards {
            clamp_upper(cursor, end, code);
        } else if self.substring {
            // The empty substring matches at a clamped start, including the end.
            code.extend([W::LocalGet(width), W::I32Eqz, W::If(BlockType::Empty)]);
            clamp_upper(cursor, end, code);
            code.extend([W::LocalGet(cursor), W::Return, W::End]);
        }
        let search_chars = linker.import(crate::wasm::archive_runtime::Import::SearchChars);
        if self.backwards {
            code.extend([W::LocalGet(cursor), W::I32Const(64), W::I32GeS]);
        } else {
            code.extend([
                W::LocalGet(end),
                W::LocalGet(cursor),
                W::I32Sub,
                W::I32Const(64),
                W::I32GeS,
            ]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(haystack),
            cast.clone(),
            W::LocalGet(cursor),
            W::LocalGet(end),
        ]);
        if self.substring {
            code.extend([W::LocalGet(needle), cast.clone()]);
        } else {
            code.push(W::RefNull(HeapType::Abstract {
                shared: false,
                ty: wasm_encoder::AbstractHeapType::Array,
            }));
        }
        code.extend([W::LocalGet(component), W::LocalGet(tail)]);
        if self.substring {
            code.push(W::I32Const(2 | i32::from(self.backwards)));
        } else {
            code.extend([
                W::LocalGet(width),
                W::I32Const(2),
                W::I32Eq,
                W::I32Const(4),
                W::I32Mul,
                W::I32Const(i32::from(self.backwards)),
                W::I32Or,
            ]);
        }
        code.extend([W::Call(search_chars), W::Return, W::End]);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(cursor),
        ]);
        if self.backwards {
            code.extend([W::I32Const(0), W::I32LtS]);
        } else {
            code.extend([W::LocalGet(end), W::I32GtS]);
        }
        code.push(W::BrIf(1));
        if self.substring {
            code.extend([
                W::I32Const(0),
                W::LocalSet(component),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(component),
                W::LocalGet(width),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(cursor),
                W::Return,
                W::End,
            ]);
            code.extend([
                W::LocalGet(haystack),
                cast,
                W::LocalGet(cursor),
                W::LocalGet(component),
                W::I32Add,
                W::ArrayGetU(chars),
            ]);
            code.extend(unit(needle, component, chars));
            code.extend([
                W::I32Ne,
                W::BrIf(1),
                W::LocalGet(component),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(component),
                W::Br(0),
                W::End,
                W::End,
            ]);
        } else {
            code.extend(unit(haystack, cursor, chars));
            code.extend([
                W::LocalGet(component),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(width),
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(haystack),
                cast,
                W::LocalGet(cursor),
                W::I32Const(1),
                W::I32Add,
                W::ArrayGetU(chars),
                W::LocalGet(tail),
                W::I32Eq,
                W::End,
                W::If(BlockType::Empty),
                W::LocalGet(cursor),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        code.extend([
            W::LocalGet(cursor),
            W::I32Const(if self.backwards { -1 } else { 1 }),
            W::I32Add,
            W::LocalSet(cursor),
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(-1),
        ]);
        [
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
        ]
    }
}

fn clamp_upper(cursor: u32, end: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(cursor),
        W::LocalGet(end),
        W::LocalGet(cursor),
        W::LocalGet(end),
        W::I32LtS,
        W::Select,
        W::LocalSet(cursor),
    ]);
}

fn check_range<R: Read + Seek>(
    string: u32,
    chars: u32,
    length: u32,
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32GtS,
        W::I32Or,
        W::LocalGet(3),
        W::LocalGet(length),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    for (prefix, local) in [
        ("Range [", 2),
        (", ", 3),
        (") out of bounds for length ", length),
    ] {
        code.extend([
            W::Call(concat::word(prefix, linker)),
            W::LocalGet(local),
            W::I64ExtendI32S,
            W::Call(linker.integral_chars()),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(string),
        ]);
    }
    code.extend([W::Call(linker.concatenate_strings(6)), W::LocalSet(detail)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::StringIndexOutOfBoundsException),
        W::RefNull(NULL_REF),
        W::LocalGet(detail),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
}

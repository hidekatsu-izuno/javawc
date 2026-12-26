//! Late-binding Scanner spliterators. The stream owns a close handler but
//! terminal operations alone leave the scanner usable at its current position.
use super::*;
use crate::wasm::bytecode::{sam, streams};

const SCANNER: u32 = 0;
const PATTERN_SLOT: u32 = 1;
const EXPECTED: u32 = 2;
const ADVANCE_EMPTY: u32 = 3;
const FLAGS: i32 = 0x10 | 0x100 | 0x400; // ORDERED | NONNULL | IMMUTABLE

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Tokens,
    Find(bool),
    Advance,
    Estimate,
    Characteristics,
    Close,
    Split,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Tokens | Self::Find(_) => {
                let tokens = matches!(self, Self::Tokens);
                if !tokens {
                    nonnull(1, linker, code);
                }
                field(class, CLOSED, 0, code);
                reject(
                    Builtin::IllegalStateException,
                    "Scanner closed",
                    linker,
                    code,
                );
                code.push(W::LocalGet(0));
                if tokens {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.push(W::LocalGet(1));
                    if matches!(self, Self::Find(true)) {
                        code.push(W::Call(static_call(
                            class, PATTERN, "compile", COMPILE, linker,
                        )?));
                    }
                }
                let split = linker.builtin_instance(Builtin::Collections(Class::ScannerStream));
                let local = if tokens { 1 } else { 2 };
                code.extend([
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::StructNew(split),
                    W::LocalTee(local),
                    W::I32Const(0),
                    W::Call(static_call(
                        class,
                        Builtin::Streams(streams::Class::StreamSupport),
                        "stream",
                        "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
                        linker,
                    )?),
                    W::LocalGet(local),
                    W::Call(virtual_call(
                        Builtin::Streams(streams::Class::Base),
                        "onClose",
                        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
                        linker,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Advance => return advance(class, linker, code),
            Self::Estimate => code.push(W::I64Const(i64::MAX)),
            Self::Characteristics => code.push(W::I32Const(FLAGS)),
            Self::Close => {
                field(class, SCANNER, 0, code);
                code.push(W::Call(virtual_call(OWNER, "close", "()V", linker)?));
            }
            Self::Split => {
                // Batch only when splitting was explicitly requested.
                let adapters = Builtin::Collections(Class::Spliterators);
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        adapters,
                        "iterator",
                        "(Ljava/util/Spliterator;)Ljava/util/Iterator;",
                        linker,
                    )?),
                    W::I32Const(FLAGS),
                    W::Call(static_call(
                        class,
                        adapters,
                        "spliteratorUnknownSize",
                        "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Collections(Class::Spliterator),
                        "trySplit",
                        "()Ljava/util/Spliterator;",
                        linker,
                    )?),
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn advance<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE_LOCAL: u32 = 2;
    const ITEM: u32 = 3;
    let scanner = linker.classes.load_builtin(OWNER);
    nonnull(1, linker, code);
    field(class, SCANNER, 0, code);
    code.push(W::LocalSet(SOURCE_LOCAL));
    field(scanner, CLOSED, SOURCE_LOCAL, code);
    reject(
        Builtin::IllegalStateException,
        "Scanner closed",
        linker,
        code,
    );
    let changed = linker.exception(Builtin::ConcurrentModificationException);
    let check = |code: &mut Vec<W<'static>>| {
        field(class, EXPECTED, 0, code);
        field(scanner, MOD_COUNT, SOURCE_LOCAL, code);
        code.extend([W::I32Ne, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(changed));
        code.push(W::End);
    };
    field(class, EXPECTED, 0, code);
    code.extend([W::I32Const(0), W::I32GeS, W::If(BlockType::Empty)]);
    check(code);
    code.push(W::End);

    // A branch out of this block reports exhaustion and records the version.
    code.push(W::Block(BlockType::Empty));
    field(class, PATTERN_SLOT, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(SOURCE_LOCAL),
        W::Call(virtual_call(OWNER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(SOURCE_LOCAL),
        W::Call(virtual_call(OWNER, "next", STRING, linker)?),
        W::LocalSet(ITEM),
        W::Else,
    ]);
    // After a zero-length match resume one UTF-16 unit later. At the
    // current buffer boundary, read again before deciding this is EOF.
    field(class, ADVANCE_EMPTY, 0, code);
    code.extend([W::If(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(scanner, POSITION, SOURCE_LOCAL, code);
    field(scanner, SOURCE, SOURCE_LOCAL, code);
    code.extend([
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    field(scanner, OPEN, SOURCE_LOCAL, code);
    code.extend([
        W::I32Eqz,
        W::BrIf(4),
        W::LocalGet(SOURCE_LOCAL),
        W::I32Const(0),
        W::Call(read_call(scanner, linker)?),
        W::Br(1),
        W::End,
        W::End,
        W::LocalGet(SOURCE_LOCAL),
        cast(scanner),
    ]);
    field(scanner, POSITION, SOURCE_LOCAL, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: scanner,
            field_index: POSITION,
        },
        W::End,
        W::LocalGet(SOURCE_LOCAL),
    ]);
    field(class, PATTERN_SLOT, 0, code);
    code.extend([
        W::I32Const(0),
        W::Call(virtual_call(
            OWNER,
            "findWithinHorizon",
            FIND_PATTERN,
            linker,
        )?),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(SOURCE_LOCAL),
        W::Call(virtual_call(OWNER, "match", MATCH_RESULT, linker)?),
        W::LocalSet(ITEM),
    ]);
    let result = Builtin::Text(text::Class::MatchResult);
    let start = virtual_call(result, "start", "()I", linker)?;
    let end = virtual_call(result, "end", "()I", linker)?;
    set_field(class, ADVANCE_EMPTY, code, |code| {
        code.extend([
            W::LocalGet(ITEM),
            W::Call(start),
            W::LocalGet(ITEM),
            W::Call(end),
            W::I32Eq,
        ])
    });
    // The stream handles its own empty-match advancement.
    code.extend([
        W::LocalGet(SOURCE_LOCAL),
        cast(scanner),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: scanner,
            field_index: EMPTY_HORIZON,
        },
    ]);
    // Match results belong to the stream and must not replace Scanner.match().
    code.extend([
        W::LocalGet(SOURCE_LOCAL),
        cast(scanner),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: scanner,
            field_index: LAST_MATCH,
        },
        W::End,
        W::End,
    ]);
    set_field(class, EXPECTED, code, |code| {
        field(scanner, MOD_COUNT, SOURCE_LOCAL, code)
    });
    code.extend([
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            Builtin::Sam(sam::CONSUMER),
            "accept",
            "(Ljava/lang/Object;)V",
            linker,
        )?),
    ]);
    check(code);
    code.push(W::I32Const(1));
    Ok(vec![PAYLOAD; 2])
}

//! Pull lines directly from the immutable UTF-16 backing array. Each split
//! owns a disjoint interval whose endpoints never bisect a CRLF pair.
use super::*;

const TEXT: u32 = 0;
const POSITION: u32 = 1;
const FENCE: u32 = 2;
const FLAGS: i32 = 0x10 | 0x100 | 0x400; // ORDERED, NONNULL, IMMUTABLE

pub(in crate::wasm::bytecode) fn string_lines<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> [ValType; 1] {
    code.extend(super::super::standard::text(0, string, chars));
    code.extend([
        W::LocalTee(1),
        W::I32Const(0),
        W::LocalGet(1),
        cast(chars),
        W::ArrayLen,
        W::StructNew(instance(StringLinesSplit, linker)),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(instance(SpliteratorCursor, linker)),
        W::LocalSet(1),
    ]);
    pipeline::source(
        Stage::ReferenceSpliterator,
        W::LocalGet(1),
        W::I32Const(0),
        W::I32Const(FLAGS),
        linker,
        code,
    );
    [PAYLOAD]
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Advance,
    Each,
    Estimate,
    Flags,
    Split,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = instance(StringLinesSplit, linker);
        match self {
            Self::Flags => code.push(W::I32Const(FLAGS)),
            Self::Estimate => {
                // A bound in UTF-16 units, including one possible final line.
                code.extend(field(class, 0, FENCE));
                code.extend(field(class, 0, POSITION));
                code.extend([W::I32Sub, W::I32Const(1), W::I32Add, W::I64ExtendI32S]);
            }
            Self::Advance | Self::Each => {
                let message = if matches!(self, Self::Each) {
                    "forEachRemaining action missing"
                } else {
                    "tryAdvance action missing"
                };
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::NullPointerException),
                    W::Call(super::super::concat::word(message, linker)),
                    code,
                );
                code.push(W::End);
                if matches!(self, Self::Each) {
                    let advance = call(
                        "java/util/Spliterator",
                        "tryAdvance",
                        "(Ljava/util/function/Consumer;)Z",
                        linker,
                    )?;
                    code.extend([
                        W::Loop(BlockType::Empty),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(advance),
                        W::BrIf(0),
                        W::End,
                    ]);
                } else {
                    return traverse(class, false, linker, code);
                }
            }
            Self::Split => return traverse(class, true, linker, code),
        }
        Ok(Vec::new())
    }
}

fn traverse<R: Read + Seek>(
    class: u32,
    split: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let text = if split { 1 } else { 2 };
    let start = text + 1;
    let end = text + 2;
    let pos = text + 3;
    let unit = text + 4;
    let length = text + 5;
    let output = text + 6;
    let mut locals = vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ];
    code.extend(field(class, 0, TEXT));
    code.push(W::LocalSet(text));
    code.extend(field(class, 0, FENCE));
    code.push(W::LocalSet(end));
    code.extend(field(class, 0, POSITION));
    code.push(W::LocalTee(start));
    if split {
        code.extend([W::LocalGet(end), W::I32Add, W::I32Const(1), W::I32ShrU]);
    } else {
        code.extend([W::LocalGet(end), W::I32Eq]);
        pipeline::return_if_exhausted(code);
        code.push(W::LocalGet(start));
    }
    code.push(W::LocalSet(pos));
    if !split {
        locals.extend([ValType::I32, PAYLOAD]);
    }
    scan(
        chars,
        text,
        end,
        pos,
        unit,
        (!split).then_some((start, length)),
        code,
    );
    if split {
        code.extend([
            W::LocalGet(pos),
            W::LocalGet(end),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    // Commit before calling user code, including a throwing or reentrant consumer.
    code.extend(write(class, 0, POSITION, W::LocalGet(pos)));
    if split {
        code.extend([
            W::LocalGet(text),
            W::LocalGet(start),
            W::LocalGet(pos),
            W::StructNew(class),
        ]);
    } else {
        let string = linker.runtime_string();
        let accept = call(CONSUMER, "accept", "(Ljava/lang/Object;)V", linker)?;
        code.push(W::LocalGet(1));
        let canonical_empty = linker.classes.target_release() >= 17;
        if canonical_empty {
            code.extend([
                W::LocalGet(length),
                W::I32Eqz,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(linker.string_literal(&[]).1),
                W::Else,
            ]);
        }
        code.extend([
            W::LocalGet(length),
            W::ArrayNewDefault(chars),
            W::LocalTee(output),
            cast(chars),
            W::I32Const(0),
            W::LocalGet(text),
            cast(chars),
            W::LocalGet(start),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::LocalGet(output),
            W::StructNew(string),
        ]);
        if canonical_empty {
            code.push(W::End);
        }
        code.extend([W::Call(accept), W::I32Const(1)]);
    }
    Ok(locals)
}

// Leave pos just after the terminator. Only tryAdvance needs the content length.
fn scan(
    chars: u32,
    text: u32,
    end: u32,
    pos: u32,
    unit: u32,
    bounds: Option<(u32, u32)>,
    code: &mut Vec<W<'static>>,
) {
    let read = || {
        [
            W::LocalGet(text),
            cast(chars),
            W::LocalGet(pos),
            W::ArrayGetU(chars),
        ]
    };
    let step = || {
        [
            W::LocalGet(pos),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(pos),
        ]
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(pos),
        W::LocalGet(end),
        W::I32Eq,
        W::BrIf(1),
    ]);
    code.extend(read());
    code.extend([
        W::LocalTee(unit),
        W::I32Const(10),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(unit),
        W::I32Const(13),
        W::I32Eq,
        W::BrIf(1),
    ]);
    code.extend(step());
    code.extend([W::Br(0), W::End, W::End]);
    if let Some((start, length)) = bounds {
        code.extend([
            W::LocalGet(pos),
            W::LocalGet(start),
            W::I32Sub,
            W::LocalSet(length),
        ]);
    }
    code.extend([
        W::LocalGet(pos),
        W::LocalGet(end),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(step());
    code.extend([
        W::LocalGet(unit),
        W::I32Const(13),
        W::I32Eq,
        W::LocalGet(pos),
        W::LocalGet(end),
        W::I32LtU,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    code.extend(read());
    code.extend([W::I32Const(10), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(step());
    code.extend([W::End, W::End, W::End]);
}

// An unmodified lines source cannot call application code during count().
// Keep the spliterator unsized, including for limit/skip and mapped streams.
pub(super) fn count<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 1;
    const SOURCE: u32 = 2;
    const TEXT_LOCAL: u32 = 3;
    const END: u32 = 4;
    const POS: u32 = 5;
    const UNIT: u32 = 6;
    let mut locals = vec![ValType::I64];
    if linker.classes.loaded(StringLinesSplit.name()).is_none() {
        return Ok(locals);
    }
    let class = instance(StringLinesSplit, linker);
    let chars = linker.classes.load("[C")?;
    locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
    code.extend(field(stream, 0, pipeline::KIND));
    code.extend([
        W::I32Const(Stage::ReferenceSpliterator as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    spliterator::reference_source(stream, 0, linker, code);
    code.extend([
        W::LocalTee(SOURCE),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
    for (slot, local) in [(TEXT, TEXT_LOCAL), (POSITION, POS), (FENCE, END)] {
        code.extend(field(class, SOURCE, slot));
        code.push(W::LocalSet(local));
    }
    code.extend([
        W::I64Const(0),
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
    ]);
    scan(chars, TEXT_LOCAL, END, POS, UNIT, None, code);
    code.extend([
        W::LocalGet(COUNT),
        W::I64Const(1),
        W::I64Add,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(write(class, SOURCE, POSITION, W::LocalGet(END)));
    code.extend([W::LocalGet(COUNT), W::Return, W::End, W::End]);
    Ok(locals)
}

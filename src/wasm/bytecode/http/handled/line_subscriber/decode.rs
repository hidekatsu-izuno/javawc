//! Decode queued byte buffers and find the next complete line.

use crate::wasm::{archive_runtime::text_decoder::NEED_BYTES, bytecode::nio};

use super::*;

const UNIT: u32 = 1;
const BUFFER: u32 = 2;
const COUNT: u32 = 3;
const PATTERN_LOCAL: u32 = 4;
const PREFIX_LOCAL: u32 = 5;
const MATCHED_LOCAL: u32 = 6;

pub(super) fn scan<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let append = virtual_call(
        linker,
        Builtin::StringBuilder.name(),
        "append",
        "(C)Ljava/lang/StringBuilder;",
        false,
    )?;
    let append_range = virtual_call(
        linker,
        Builtin::StringBuilder.name(),
        "append",
        "([CII)Ljava/lang/StringBuilder;",
        false,
    )?;
    let chars = linker.classes.load("[C")?;
    let ints = linker.classes.load("[I")?;
    code.extend(get(class, 0, SEPARATOR));
    code.push(W::LocalSet(PATTERN_LOCAL));
    code.extend(get(class, 0, PREFIX));
    code.push(W::LocalSet(PREFIX_LOCAL));
    // All terminators share the same line construction code after the loop.
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(get(class, 0, CARRY));
    code.extend([
        W::LocalTee(UNIT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, 0, DECODER));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(internal("readGuestUnit", READ_UNIT, linker)?),
        W::Else,
    ]);
    decoder(class, code);
    code.extend([
        W::Call(linker.import(Import::Utf8DecoderRead)),
        W::End,
        W::LocalSet(UNIT),
        W::Else,
    ]);
    set(class, 0, CARRY, W::I32Const(-1), code);
    code.extend([
        W::End,
        W::LocalGet(UNIT),
        W::I32Const(NEED_BYTES),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, 0, DECODER));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    refill(class, linker, code)?;
    code.extend([W::Br(1), W::End]);

    code.extend([
        W::LocalGet(UNIT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    // A partial separator at EOF is ordinary text.
    code.extend(get(class, 0, MATCHED));
    code.extend([W::LocalTee(COUNT), W::If(BlockType::Empty)]);
    append_prefix(class, append_range, linker, code)?;
    code.push(W::End);
    flags(class, 0, PENDING_CR, code);
    code.extend(get(class, 0, PARTIAL));
    code.extend([W::RefIsNull, W::I32Eqz, W::I32Or, W::BrIf(2)]);
    code.extend([W::RefNull(NULL_REF), W::Return, W::End]);

    code.extend([
        W::LocalGet(PATTERN_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    flags(class, 0, PENDING_CR, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(UNIT),
        W::I32Const(10),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    set(class, 0, CARRY, W::LocalGet(UNIT), code);
    code.push(W::End);
    code.push(W::Br(3));
    code.extend([
        W::End,
        W::LocalGet(UNIT),
        W::I32Const(13),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    mark(class, 0, PENDING_CR, 0, code);
    code.extend([
        W::Br(2),
        W::End,
        W::LocalGet(UNIT),
        W::I32Const(10),
        W::I32Eq,
        W::BrIf(2),
    ]);
    append_unit(class, append, linker, code)?;
    code.push(W::Else);
    code.extend(get(class, 0, MATCHED));
    code.push(W::LocalSet(MATCHED_LOCAL));
    advance(
        chars,
        ints,
        PATTERN_LOCAL,
        PREFIX_LOCAL,
        MATCHED_LOCAL,
        UNIT,
        Some((class, internal("separatorPrefixes", PATTERN, linker)?)),
        code,
    );
    code.extend([
        W::LocalGet(MATCHED_LOCAL),
        W::LocalGet(PATTERN_LOCAL),
        cast(chars),
        W::ArrayLen,
        W::I32Eq,
        W::BrIf(2),
    ]);
    // The longest matching suffix remains pending. Emit the discarded
    // prefix, then the current unit only if it is outside that suffix.
    code.extend(get(class, 0, MATCHED));
    code.extend([
        W::LocalGet(MATCHED_LOCAL),
        W::I32Sub,
        W::LocalGet(MATCHED_LOCAL),
        W::I32Eqz,
        W::I32Eqz,
        W::I32Add,
        W::LocalTee(COUNT),
        W::If(BlockType::Empty),
    ]);
    append_prefix(class, append_range, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(MATCHED_LOCAL),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    append_unit(class, append, linker, code)?;
    code.push(W::End);
    set(class, 0, MATCHED, W::LocalGet(MATCHED_LOCAL), code);
    code.extend([W::End, W::Br(0), W::End, W::End]);
    line(class, linker, code)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn decoder(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, 0, DECODER));
    code.push(W::RefAsNonNull);
}

fn refill<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = nio::Layout::load(linker)?;
    let peek = queue(linker, "peekFirst", "()Ljava/lang/Object;")?;
    let poll = queue(linker, "pollFirst", "()Ljava/lang/Object;")?;
    let push = linker.import(Import::Utf8DecoderPush);
    code.extend(get(class, 0, INPUT));
    code.extend([
        W::Call(peek),
        W::LocalTee(BUFFER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    flags(class, 0, INPUT_ENDED, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    decoder(class, code);
    code.extend(get(class, 0, CHUNK));
    code.extend([cast(layout.array), W::I32Const(-1), W::Call(push), W::Else]);

    layout.remaining(BUFFER, code);
    code.extend([
        W::LocalSet(COUNT),
        W::LocalGet(COUNT),
        W::I32Const(CHUNK_SIZE),
        W::LocalGet(COUNT),
        W::I32Const(CHUNK_SIZE),
        W::I32LtU,
        W::Select,
        W::LocalSet(COUNT),
    ]);
    code.push(W::LocalGet(BUFFER));
    code.extend(get(class, 0, CHUNK));
    code.extend([
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(read_bytes(linker)?),
        W::Drop,
    ]);
    layout.remaining(BUFFER, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(get(class, 0, INPUT));
    code.extend([W::Call(poll), W::Drop, W::End]);
    decoder(class, code);
    code.extend(get(class, 0, CHUNK));
    code.extend([
        cast(layout.array),
        W::LocalGet(COUNT),
        W::Call(push),
        W::End,
    ]);
    Ok(())
}

fn partial<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 0, PARTIAL));
    code.extend([
        W::LocalTee(BUFFER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    construct(Builtin::StringBuilder, BUFFER, linker, code)?;
    code.extend([put(class, PARTIAL), W::End, W::LocalGet(BUFFER)]);
    Ok(())
}

fn append_unit<R: Read + Seek>(
    class: u32,
    append: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    partial(class, linker, code)?;
    code.extend([W::LocalGet(UNIT), W::Call(append), W::Drop]);
    Ok(())
}

fn append_prefix<R: Read + Seek>(
    class: u32,
    append: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    partial(class, linker, code)?;
    code.extend([
        W::LocalGet(PATTERN_LOCAL),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(append),
        W::Drop,
    ]);
    Ok(())
}

fn line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let stringify = virtual_call(
        linker,
        Builtin::StringBuilder.name(),
        "toString",
        "()Ljava/lang/String;",
        false,
    )?;
    code.extend(get(class, 0, PARTIAL));
    code.extend([
        W::LocalTee(BUFFER),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    if matches!(linker.classes.target_release(), 17 | 25) {
        code.push(W::Call(linker.string_literal(&[]).1));
    } else {
        code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(linker.classes.load("[C")?),
            W::StructNew(linker.runtime_string()),
        ]);
    }
    code.extend([W::Else, W::LocalGet(BUFFER), W::Call(stringify), W::End]);
    set(class, 0, PARTIAL, W::RefNull(NULL_REF), code);
    set(class, 0, MATCHED, W::I32Const(0), code);
    mark(class, 0, 0, PENDING_CR, code);
    code.push(W::Return);
    Ok(())
}

pub(super) fn prefix_table<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PATTERN: u32 = 0;
    const TABLE: u32 = 1;
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const MATCHED: u32 = 4;
    const UNIT: u32 = 5;
    let chars = linker.classes.load("[C")?;
    let ints = linker.classes.load("[I")?;
    code.extend([
        W::LocalGet(PATTERN),
        cast(chars),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(ints),
        W::LocalSet(TABLE),
        W::I32Const(1),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PATTERN),
        cast(chars),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::LocalSet(UNIT),
    ]);
    advance(chars, ints, PATTERN, TABLE, MATCHED, UNIT, None, code);
    code.extend([
        W::LocalGet(TABLE),
        cast(ints),
        W::LocalGet(INDEX),
        W::LocalGet(MATCHED),
        W::ArraySet(ints),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TABLE),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// A mismatch resumes with the longest matching suffix, so repeated prefixes
// don't make a long line or delimiter take quadratic time to scan.
fn advance(
    chars: u32,
    ints: u32,
    pattern: u32,
    table: u32,
    matched: u32,
    unit: u32,
    lazy: Option<(u32, u32)>,
    code: &mut Vec<W<'static>>,
) {
    let equal = [
        W::LocalGet(pattern),
        cast(chars),
        W::LocalGet(matched),
        W::ArrayGetU(chars),
        W::LocalGet(unit),
        W::I32Eq,
    ];
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(matched),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    code.extend(equal.iter().cloned());
    code.push(W::BrIf(1));
    if let Some((class, build)) = lazy {
        // A one-unit prefix has no proper nonempty suffix.
        code.extend([
            W::LocalGet(matched),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(matched),
            W::Br(2),
            W::End,
            W::LocalGet(table),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(pattern),
            W::Call(build),
            W::LocalTee(table),
            put(class, PREFIX),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(table),
        cast(ints),
        W::LocalGet(matched),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(ints),
        W::LocalSet(matched),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(matched),
    ]);
    code.extend(equal);
    code.extend([W::I32Add, W::LocalSet(matched)]);
}

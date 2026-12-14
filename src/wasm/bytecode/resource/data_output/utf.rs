//! Length-prefixed Java modified UTF-8 over UTF-16 code units.

use super::*;

pub(in crate::wasm::bytecode::resource) const SOURCE: u32 = 2;
pub(in crate::wasm::bytecode::resource) const UNITS: u32 = 3;
pub(in crate::wasm::bytecode::resource) const OFFSET: u32 = 4;
pub(in crate::wasm::bytecode::resource) const UNIT: u32 = 5;
pub(in crate::wasm::bytecode::resource) const LENGTH: u32 = 6;
pub(in crate::wasm::bytecode::resource) const BUFFER: u32 = 7;
pub(in crate::wasm::bytecode::resource) const WRITTEN: u32 = 8;
const MESSAGE: u32 = 9;

pub(super) fn write<R: Read + Seek>(
    class: u32,
    cache: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    text_nonnull("writeUTF", 1, linker, code);
    measure(linker, code)?;
    code.extend([
        W::LocalGet(LENGTH),
        W::I64Const(65535),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    too_long(class, linker, code)?;
    code.push(W::End);

    write_measured(class, cache, linker, code)?;
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

// Both ObjectOutputStream and DataOutputStream use receiver 0, string 1,
// then the same locals through WRITTEN. Only writeUTF needs MESSAGE.
pub(in crate::wasm::bytecode::resource) fn measure<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    field(string, 0, 1, code);
    code.extend([
        W::LocalTee(SOURCE),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(UNITS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(UNITS),
        W::I32GeU,
        W::BrIf(1),
    ]);
    unit(chars, code);
    code.push(W::LocalGet(LENGTH));
    ascii(code);
    code.extend([
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(1),
        W::Else,
        W::I64Const(2),
        W::I64Const(3),
        W::LocalGet(UNIT),
        W::I32Const(2048),
        W::I32LtU,
        W::Select,
        W::End,
        W::I64Add,
        W::LocalSet(LENGTH),
    ]);
    advance(code);
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode::resource) fn write_short_object<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(Builtin::DataOutputStream);
    write_measured(class, Some(UTF_BUFFER), linker, code)
}

fn write_measured<R: Read + Seek>(
    class: u32,
    cache: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    if let Some(cache) = cache {
        field(class, cache, 0, code);
        code.extend([
            W::LocalTee(BUFFER),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(BUFFER),
            cast(bytes),
            W::ArrayLen,
            W::LocalGet(LENGTH),
            W::I32WrapI64,
            W::I32Const(2),
            W::I32Add,
            W::I32LtU,
            W::End,
            W::If(BlockType::Empty),
        ]);
        store(
            class,
            cache,
            [
                W::LocalGet(LENGTH),
                W::I32WrapI64,
                W::I32Const(1),
                W::I32Shl,
                W::I32Const(2),
                W::I32Add,
                W::ArrayNewDefault(bytes),
                W::LocalTee(BUFFER),
            ],
            code,
        );
        code.push(W::End);
    } else {
        code.extend([
            W::LocalGet(LENGTH),
            W::I32WrapI64,
            W::I32Const(2),
            W::I32Add,
            W::ArrayNewDefault(bytes),
            W::LocalSet(BUFFER),
        ]);
    }

    put(
        bytes,
        [
            W::LocalGet(LENGTH),
            W::I32WrapI64,
            W::I32Const(8),
            W::I32ShrU,
        ],
        code,
    );
    put(bytes, [W::LocalGet(LENGTH), W::I32WrapI64], code);
    code.extend([
        W::I32Const(0),
        W::LocalSet(OFFSET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::LocalGet(UNITS),
        W::I32GeU,
        W::BrIf(1),
    ]);
    unit(chars, code);
    ascii(code);
    code.push(W::If(BlockType::Empty));
    put(bytes, [W::LocalGet(UNIT)], code);
    code.push(W::Else);
    code.extend([
        W::LocalGet(UNIT),
        W::I32Const(2048),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    put(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(6),
            W::I32ShrU,
            W::I32Const(192),
            W::I32Or,
        ],
        code,
    );
    code.push(W::Else);
    put(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(12),
            W::I32ShrU,
            W::I32Const(224),
            W::I32Or,
        ],
        code,
    );
    continuation(bytes, 6, code);
    code.push(W::End);
    continuation(bytes, 0, code);
    code.push(W::End);
    advance(code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(BUFFER),
        W::I32Const(0),
        W::LocalGet(WRITTEN),
        W::Call(virtual_call(DATA_OUTPUT, "write", RANGE, linker)?),
    ]);
    Ok(())
}

fn unit(chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(SOURCE),
        cast(chars),
        W::LocalGet(OFFSET),
        W::ArrayGetU(chars),
        W::LocalSet(UNIT),
    ]);
}

fn ascii(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(UNIT),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(127),
        W::I32LtU,
    ]);
}

fn advance(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(OFFSET),
    ]);
}

fn put(bytes: u32, value: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(BUFFER), cast(bytes), W::LocalGet(WRITTEN)]);
    code.extend(value);
    code.extend([
        W::ArraySet(bytes),
        W::LocalGet(WRITTEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(WRITTEN),
    ]);
}

fn continuation(bytes: u32, shift: i32, code: &mut Vec<W<'static>>) {
    put(
        bytes,
        [
            W::LocalGet(UNIT),
            W::I32Const(shift),
            W::I32ShrU,
            W::I32Const(63),
            W::I32And,
            W::I32Const(128),
            W::I32Or,
        ],
        code,
    );
}

fn too_long<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let modern = linker.classes.target_release() >= 17;
    let number = linker.call(
        class,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: "(J)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let parts = if modern {
        let substring = virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::Call(concat::word("encoded string (", linker)),
            W::LocalGet(1),
            W::I32Const(0),
            W::I32Const(8),
            W::Call(substring),
            W::Call(concat::word("...", linker)),
            W::LocalGet(1),
            W::LocalGet(UNITS),
            W::I32Const(8),
            W::I32Sub,
            W::LocalGet(UNITS),
            W::Call(substring),
            W::Call(concat::word(") too long: ", linker)),
        ]);
        7
    } else {
        code.push(W::Call(concat::word("encoded string too long: ", linker)));
        3
    };
    code.extend([
        W::LocalGet(LENGTH),
        W::Call(number),
        W::Call(concat::word(" bytes", linker)),
        W::Call(linker.concatenate_strings(parts)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UtfDataFormatException),
        W::LocalGet(MESSAGE),
        code,
    );
    Ok(())
}

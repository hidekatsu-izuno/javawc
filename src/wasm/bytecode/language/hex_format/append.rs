use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Source {
    Whole,
    Range,
    Byte,
}

const APPENDABLE: Builtin = Builtin::Writer(crate::wasm::bytecode::writers::Class::Appendable);
const SINK: u32 = 1;
const INPUT: u32 = 2;
const START: u32 = 3;
const END: u32 = 4;

pub(super) fn emit<R: Read + Seek>(
    source: Source,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(source, Source::Whole) {
        nonnull(INPUT, linker, code);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(SINK),
            W::LocalGet(INPUT),
            W::I32Const(0),
            W::LocalGet(INPUT),
            W::RefCastNonNull(HeapType::Concrete(linker.classes.load("[B")?)),
            W::ArrayLen,
            W::Call(virtual_call(
                HEX,
                "formatHex",
                "(Ljava/lang/Appendable;[BII)Ljava/lang/Appendable;",
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    let cause = if matches!(source, Source::Byte) { 3 } else { 5 };
    exceptions::open_catch(code);
    if matches!(source, Source::Byte) {
        nonnull(SINK, linker, code);
        let append = virtual_call(APPENDABLE, "append", "(C)Ljava/lang/Appendable;", linker)?;
        for name in ["toHighHexDigit", "toLowHexDigit"] {
            code.extend([
                W::LocalGet(SINK),
                W::LocalGet(0),
                W::LocalGet(INPUT),
                W::Call(virtual_call(HEX, name, "(I)C", linker)?),
                W::Call(append),
                W::Drop,
            ]);
        }
    } else {
        required(SINK, "out", linker, code);
        required(INPUT, "bytes", linker, code);
        let bytes = linker.classes.load("[B")?;
        let append = virtual_call(
            APPENDABLE,
            "append",
            "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
            linker,
        )?;
        let len = virtual_call(Builtin::String, "length", "()I", linker)?;
        code.extend([
            W::LocalGet(START),
            W::LocalGet(END),
            W::LocalGet(INPUT),
            W::RefCastNonNull(HeapType::Concrete(bytes)),
            W::ArrayLen,
            W::Call(static_call(
                class,
                Builtin::Objects,
                "checkFromToIndex",
                "(III)I",
                linker,
            )?),
            W::Drop,
            W::LocalGet(START),
            W::LocalGet(END),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(SINK),
            W::Return,
            W::End,
        ]);
        let bulk = linker.classes.target_release() >= 25;
        if bulk {
            // OpenJDK 25 writes a single sequence only with empty affixes and a
            // delimiter that fits in one Latin-1 byte. Calls are observable.
            field(class, 1, 0, code);
            code.push(W::Call(len));
            field(class, 2, 0, code);
            code.extend([W::Call(len), W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
            field(class, 0, 0, code);
            code.extend([
                W::Call(len),
                W::I32Eqz,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
            ]);
            field(class, 0, 0, code);
            code.extend([W::Call(len), W::I32Const(1), W::I32Eq]);
            field(class, 0, 0, code);
            code.extend([
                W::I32Const(0),
                W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
                W::I32Const(256),
                W::I32LtU,
                W::I32And,
                W::End,
                W::If(BlockType::Empty),
                W::LocalGet(SINK),
                W::LocalGet(0),
                W::LocalGet(INPUT),
                W::LocalGet(START),
                W::LocalGet(END),
                W::Call(virtual_call(
                    HEX,
                    "formatHex",
                    "([BII)Ljava/lang/String;",
                    linker,
                )?),
                W::Call(append),
                W::Drop,
                W::LocalGet(SINK),
                W::Return,
                W::End,
                W::End,
            ]);
        } else {
            // Java 17 and 21 combine the suffix, delimiter and next prefix.
            for i in [2, 0, 1] {
                field(class, i, 0, code);
            }
            code.extend([W::Call(linker.concatenate_strings(3)), W::LocalSet(cause)]);
        }
        let append_field = |index, code: &mut Vec<W<'static>>| {
            code.push(W::LocalGet(SINK));
            field(class, index, 0, code);
            code.extend([W::Call(append), W::Drop]);
        };
        append_field(1, code);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(SINK),
            W::LocalGet(INPUT),
            W::RefCastNonNull(HeapType::Concrete(bytes)),
            W::LocalGet(START),
            W::ArrayGetS(bytes),
            W::Call(virtual_call(
                HEX,
                "toHexDigits",
                "(Ljava/lang/Appendable;B)Ljava/lang/Appendable;",
                linker,
            )?),
            W::Drop,
            W::LocalGet(START),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(START),
            W::LocalGet(END),
            W::I32Eq,
            W::BrIf(1),
        ]);
        if bulk {
            for i in [2, 0, 1] {
                append_field(i, code);
            }
        } else {
            code.extend([
                W::LocalGet(cause),
                W::Call(len),
                W::If(BlockType::Empty),
                W::LocalGet(SINK),
                W::LocalGet(cause),
                W::Call(append),
                W::Drop,
                W::End,
            ]);
        }
        code.extend([W::Br(0), W::End, W::End]);
        append_field(2, code);
    }
    code.extend([W::LocalGet(SINK), W::Return]);
    exceptions::close_catch(code);
    let io = linker.exception(Builtin::IOException);
    let message = virtual_call(
        Builtin::IOException,
        "getMessage",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(cause),
        W::Call(message),
        W::LocalSet(cause + 1),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::UncheckedIOException),
        W::LocalGet(cause),
        W::LocalGet(cause + 1),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD, PAYLOAD])
}

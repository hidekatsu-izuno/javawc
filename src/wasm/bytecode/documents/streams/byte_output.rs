//! ByteArrayOutputStream storage is shared with subclasses and writeTo targets.
use super::*;
use crate::wasm::bytecode::{arrays, boxing::Primitive, concat, streams::Class as Stream};

pub(super) fn init<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if explicit {
        let decimal = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::Call(concat::word("Negative initial size: ", linker)),
            W::LocalGet(1),
            W::Call(decimal),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(2),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(2),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        if explicit {
            W::LocalGet(1)
        } else {
            W::I32Const(32)
        },
        W::ArrayNewDefault(linker.classes.load("[B")?),
        store(class, BYTE_BUFFER),
    ]);
    Ok(if explicit { vec![PAYLOAD] } else { Vec::new() })
}

fn copy_of<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::Streams(Stream::Arrays),
        "copyOf",
        "([BI)[B",
        linker,
    )
}

pub(super) fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, BYTE_BUFFER, 0, code);
    field(class, BYTE_COUNT, 0, code);
    code.push(W::Call(copy_of(class, linker)?));
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let count = if range { 4 } else { 2 };
    let next = count + 1;
    let buffer = count + 2;
    let capacity = count + 3;
    if range {
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            cast(bytes),
            W::ArrayLen,
            W::LocalSet(capacity),
        ]);
        check_range(capacity, 2, 3, linker, code);
    }
    field(class, BYTE_COUNT, 0, code);
    code.extend([
        W::LocalTee(count),
        if range {
            W::LocalGet(3)
        } else {
            W::I32Const(1)
        },
        W::I32Add,
        W::LocalTee(next),
        W::LocalGet(count),
        W::I32LtS,
    ]);
    reject(Builtin::OutOfMemoryError, linker, code);
    field(class, BYTE_BUFFER, 0, code);
    code.push(W::LocalSet(buffer));
    nonnull(buffer, linker, code);
    // A growth detaches any previously exposed arrays. Copy all capacity
    // (including unused bytes), just as Arrays.copyOf does in the JDK.
    code.extend([
        W::LocalGet(buffer),
        cast(bytes),
        W::ArrayLen,
        W::LocalTee(capacity),
        W::LocalGet(next),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(buffer),
        W::LocalGet(next),
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Shl,
        W::LocalTee(capacity),
        W::LocalGet(next),
        W::LocalGet(capacity),
        W::I32GtS,
        W::Select,
        W::Call(copy_of(class, linker)?),
        W::LocalTee(buffer),
        store(class, BYTE_BUFFER),
        W::End,
    ]);
    if range {
        // The input may alias buf, including a self-write that grows buf.
        let copy = static_call(
            class,
            Builtin::System,
            "arraycopy",
            "(Ljava/lang/Object;ILjava/lang/Object;II)V",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(buffer),
            W::LocalGet(count),
            W::LocalGet(3),
            W::Call(copy),
        ]);
    } else {
        arrays::check_index(
            buffer,
            count,
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            code,
        );
        code.extend([
            W::LocalGet(buffer),
            cast(bytes),
            W::LocalGet(count),
            W::LocalGet(1),
            W::ArraySet(bytes),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(next),
        store(class, BYTE_COUNT),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, ValType::I32])
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    charset: Option<CharsetArg>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let descriptor = match charset {
        None => "([BIII)V",
        Some(CharsetArg::Default) => "([BII)V",
        Some(CharsetArg::Name) => "([BIILjava/lang/String;)V",
        Some(CharsetArg::Object) => "([BIILjava/nio/charset/Charset;)V",
    };
    let string = linker.builtin_instance(Builtin::String);
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: Builtin::String.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            string,
            string,
        )?
        .expect("String byte range constructor");
    let local = if matches!(charset, Some(CharsetArg::Default)) {
        1
    } else {
        2
    };
    code.extend([W::StructNewDefault(string), W::LocalTee(local)]);
    field(class, BYTE_BUFFER, 0, code);
    if charset.is_none() {
        code.push(W::LocalGet(1));
    }
    code.push(W::I32Const(0));
    field(class, BYTE_COUNT, 0, code);
    if matches!(charset, Some(CharsetArg::Name | CharsetArg::Object)) {
        code.push(W::LocalGet(1));
    }
    code.extend([W::Call(constructor), W::LocalGet(local)]);
    Ok(vec![PAYLOAD])
}

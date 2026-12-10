//! JVM DeflaterOutputStream and RFC 1952 GZIP framing over Java OutputStream.

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, checksum, codec::DEFLATER};
use crate::{
    java::classfile::{MethodRef, PROTECTED, PUBLIC, SYNCHRONIZED},
    wasm::bytecode::{
        concat,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, PAYLOAD, TAG},
        print_stream::OUT,
        resource::output::FILTER_FIELDS,
    },
};
use wasm_encoder::BlockType;

const STREAM: Builtin = Builtin::ZipReader(Class::Deflating);
const OUTPUT: Builtin = Builtin::OutputStream;
const INIT_DEFAULT: &str = "(Ljava/io/OutputStream;)V";
const INIT_FLUSH: &str = "(Ljava/io/OutputStream;Z)V";
const INIT_SIZE: &str = "(Ljava/io/OutputStream;I)V";
const INIT_SIZE_FLUSH: &str = "(Ljava/io/OutputStream;IZ)V";
const INIT_DEFLATER: &str = "(Ljava/io/OutputStream;Ljava/util/zip/Deflater;)V";
const INIT_DEFLATER_SIZE: &str = "(Ljava/io/OutputStream;Ljava/util/zip/Deflater;I)V";
const INIT_DEFLATER_FLUSH: &str = "(Ljava/io/OutputStream;Ljava/util/zip/Deflater;Z)V";
const INIT_DEFLATER_FULL: &str = "(Ljava/io/OutputStream;Ljava/util/zip/Deflater;IZ)V";
const RANGE: &str = "([BII)V";
const CHECKSUM: Builtin = checksum::CRC;
pub(in crate::wasm::bytecode) const DEF: u32 = FILTER_FIELDS.len() as u32;
pub(in crate::wasm::bytecode) const BUFFER: u32 = DEF + 1;
const CLOSED: u32 = DEF + 2;
const SYNC: u32 = DEF + 3;
pub(super) const OWNED: u32 = DEF + 4;
pub(in crate::wasm::bytecode) const CRC: u32 = DEF + 5;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
pub(super) const GZIP_FIELDS: &[ValType] = &[PAYLOAD];
const BUFFER_SIZE: i32 = 512;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init {
        gzip: bool,
        supplied: bool,
        size: bool,
        flush: bool,
    },
    WriteByte,
    WriteRange(bool),
    Deflate,
    Flush,
    Finish(bool),
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Deflating, "<init>", INIT_DEFAULT | INIT_FLUSH) =>
            Self::Init { gzip: false, supplied: false, size: false, flush: descriptor == INIT_FLUSH },
        (Class::Deflating, "<init>", INIT_DEFLATER | INIT_DEFLATER_SIZE | INIT_DEFLATER_FLUSH | INIT_DEFLATER_FULL) =>
            Self::Init { gzip: false, supplied: true, size: matches!(descriptor, INIT_DEFLATER_SIZE | INIT_DEFLATER_FULL), flush: matches!(descriptor, INIT_DEFLATER_FLUSH | INIT_DEFLATER_FULL) },
        (Class::GzipOutput, "<init>", INIT_DEFAULT | INIT_FLUSH | INIT_SIZE | INIT_SIZE_FLUSH) =>
            Self::Init { gzip: true, supplied: false, size: matches!(descriptor, INIT_SIZE | INIT_SIZE_FLUSH), flush: matches!(descriptor, INIT_FLUSH | INIT_SIZE_FLUSH) },
        (Class::Deflating, "write", "(I)V") => Self::WriteByte,
        (Class::Deflating | Class::GzipOutput, "write", RANGE) => Self::WriteRange(class == Class::GzipOutput),
        (Class::Deflating, "deflate", "()V") => Self::Deflate,
        (Class::Deflating, "flush", "()V") => Self::Flush,
        (Class::Deflating | Class::GzipOutput, "finish", "()V") => Self::Finish(class == Class::GzipOutput),
        (Class::Deflating, "close", "()V") => Self::Close,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Deflate => PROTECTED,
            Self::WriteRange(true) => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[B")?;
        let base = linker.classes.load_builtin(STREAM);
        match self {
            Self::Init {
                gzip,
                supplied,
                size,
                flush,
            } => init(
                class,
                base,
                array,
                [gzip, supplied, size, flush],
                linker,
                code,
            ),
            Self::WriteByte => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                    W::I32Const(0),
                    W::I32Const(1),
                    W::Call(virtual_call(STREAM, "write", RANGE, linker)?),
                ]);
                Ok(vec![])
            }
            Self::WriteRange(true) => {
                let target = MethodRef {
                    class: STREAM.name().into(),
                    name: "write".into(),
                    descriptor: RANGE.into(),
                };
                let (write, _) = linker.special_call(class, &target, false)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(write),
                ]);
                field(class, CRC, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(CHECKSUM, "update", RANGE, linker)?),
                ]);
                Ok(vec![])
            }
            Self::WriteRange(false) => {
                def_call(base, "finished", "()Z", linker, code)?;
                fail_if(
                    Builtin::IOException,
                    "write beyond end of stream",
                    linker,
                    code,
                );
                checksum::range(array, Builtin::IndexOutOfBoundsException, linker, code);
                code.extend([
                    W::LocalGet(3),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                field(base, DEF, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(DEFLATER, "setInput", RANGE, linker)?),
                ]);
                drain(base, "needsInput", linker, code)?;
                Ok(vec![])
            }
            Self::Deflate => {
                field(base, BUFFER, 0, code);
                code.push(W::LocalSet(1));
                compress(base, array, 1, 2, false, linker, code)?;
                write_positive(base, 1, 2, linker, code)?;
                Ok(vec![PAYLOAD, ValType::I32])
            }
            Self::Flush => flush(base, array, linker, code),
            Self::Finish(false) => finish(base, linker, code),
            Self::Finish(true) => finish_gzip(class, base, array, linker, code),
            Self::Close => close(base, linker, code),
        }
    }
}

fn init<R: Read + Seek>(
    class: u32,
    base: u32,
    array: u32,
    [gzip, supplied, sized, synced]: [bool; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let size = 2 + u32::from(supplied);
    let sync = size + u32::from(sized);
    let def = sync + u32::from(synced);
    nonnull(1, linker, code);
    if supplied {
        nonnull(2, linker, code);
        code.push(W::LocalGet(2));
    } else {
        let ty = linker.builtin_instance(DEFLATER);
        let ctor = MethodRef {
            class: DEFLATER.name().into(),
            name: "<init>".into(),
            descriptor: "(IZ)V".into(),
        };
        let target = linker
            .construct(class, &ctor, ty, ty)?
            .expect("Deflater(int,boolean)");
        code.extend([
            W::StructNewDefault(ty),
            W::LocalTee(def),
            W::I32Const(-1),
            W::I32Const(i32::from(gzip)),
            W::Call(target),
            W::LocalGet(def),
        ]);
    }
    code.push(W::LocalSet(def));
    if sized {
        code.extend([W::LocalGet(size), W::I32Const(0), W::I32LeS]);
        fail_if(
            Builtin::IllegalArgumentException,
            "buffer size <= 0",
            linker,
            code,
        );
    }
    set(base, OUT, [W::LocalGet(1)], code);
    set(base, DEF, [W::LocalGet(def)], code);
    set(
        base,
        BUFFER,
        [
            if sized {
                W::LocalGet(size)
            } else {
                W::I32Const(BUFFER_SIZE)
            },
            W::ArrayNewDefault(array),
        ],
        code,
    );
    set(
        base,
        SYNC,
        [if synced {
            W::LocalGet(sync)
        } else {
            W::I32Const(0)
        }],
        code,
    );
    set(base, OWNED, [W::I32Const(i32::from(!supplied))], code);
    if gzip {
        let crc = linker.builtin_instance(CHECKSUM);
        set(class, CRC, [W::StructNewDefault(crc)], code);
        field(base, OUT, 0, code);
        let os = if linker.classes.target_release() <= 11 {
            0
        } else {
            255
        };
        code.extend([31, 139, 8, 0, 0, 0, 0, 0, 0, os].map(W::I32Const));
        code.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 10,
            },
            W::Call(virtual_call(OUTPUT, "write", "([B)V", linker)?),
        ]);
    }
    Ok(vec![PAYLOAD])
}

fn set<const N: usize>(class: u32, slot: u32, value: [W<'static>; N], code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}

fn fail_if<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    let class = linker.exception(kind);
    let message = W::Call(concat::word(message, linker));
    exceptions::throw_new_with_message(class, message, code);
    code.push(W::End);
}

fn def_call<R: Read + Seek>(
    base: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(base, DEF, 0, code);
    code.push(W::Call(virtual_call(DEFLATER, name, descriptor, linker)?));
    Ok(())
}

fn drain<R: Read + Seek>(
    base: u32,
    stop: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let deflate = MethodRef {
        class: STREAM.name().into(),
        name: "deflate".into(),
        descriptor: "()V".into(),
    };
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    def_call(base, stop, "()Z", linker, code)?;
    code.extend([
        W::BrIf(1),
        W::LocalGet(0),
        W::Call(linker.virtual_call(base, &deflate, false)?.0),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn compress<R: Read + Seek>(
    base: u32,
    array: u32,
    buffer: u32,
    count: u32,
    flush: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(base, DEF, 0, code);
    code.extend([
        W::LocalGet(buffer),
        W::I32Const(0),
        W::LocalGet(buffer),
        cast(array),
        W::ArrayLen,
    ]);
    let descriptor = if flush {
        code.push(W::I32Const(2));
        "([BIII)I"
    } else {
        "([BII)I"
    };
    code.extend([
        W::Call(virtual_call(DEFLATER, "deflate", descriptor, linker)?),
        W::LocalSet(count),
    ]);
    Ok(())
}

fn write_positive<R: Read + Seek>(
    base: u32,
    buffer: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(count),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    write(base, buffer, count, linker, code)?;
    code.push(W::End);
    Ok(())
}

fn write<R: Read + Seek>(
    base: u32,
    buffer: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(base, OUT, 0, code);
    code.extend([
        W::LocalGet(buffer),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?),
    ]);
    Ok(())
}

fn flush<R: Read + Seek>(
    base: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCRATCH: u32 = 1;
    const COUNT: u32 = 2;
    field(base, SYNC, 0, code);
    def_call(base, "finished", "()Z", linker, code)?;
    code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    field(base, BUFFER, 0, code);
    code.extend([
        W::LocalTee(SCRATCH),
        cast(array),
        W::ArrayLen,
        W::I32Const(7),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(BUFFER_SIZE),
        W::ArrayNewDefault(array),
        W::LocalSet(SCRATCH),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    compress(base, array, SCRATCH, COUNT, true, linker, code)?;
    code.extend([W::LocalGet(COUNT), W::I32Const(0), W::I32LeS, W::BrIf(1)]);
    write(base, SCRATCH, COUNT, linker, code)?;
    code.extend([
        W::LocalGet(COUNT),
        W::LocalGet(SCRATCH),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(0),
        W::End,
        W::End,
        W::End,
    ]);
    field(base, OUT, 0, code);
    code.push(W::Call(virtual_call(OUTPUT, "flush", "()V", linker)?));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn finish<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let guard = linker.classes.target_release() >= 25;
    if guard {
        exceptions::open_catch(code);
    }
    def_call(base, "finished", "()Z", linker, code)?;
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    def_call(base, "finish", "()V", linker, code)?;
    drain(base, "finished", linker, code)?;
    let mut locals = vec![];
    if guard {
        finish_cleanup(base, 1, linker, code)?;
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn finish_gzip<R: Read + Seek>(
    class: u32,
    base: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCRATCH: u32 = 1;
    const COUNT: u32 = 2;
    const VALUE: u32 = 3;
    let guard = linker.classes.target_release() >= 25;
    if guard {
        exceptions::open_catch(code);
    }
    def_call(base, "finished", "()Z", linker, code)?;
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    def_call(base, "finish", "()V", linker, code)?;
    field(base, BUFFER, 0, code);
    code.extend([
        W::LocalSet(SCRATCH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    def_call(base, "finished", "()Z", linker, code)?;
    code.push(W::BrIf(1));
    compress(base, array, SCRATCH, COUNT, false, linker, code)?;
    def_call(base, "finished", "()Z", linker, code)?;
    code.extend([
        W::LocalGet(COUNT),
        W::LocalGet(SCRATCH),
        cast(array),
        W::ArrayLen,
        W::I32Const(8),
        W::I32Sub,
        W::I32LeS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    trailer(class, base, array, [SCRATCH, COUNT, VALUE], linker, code)?;
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(8),
        W::I32Add,
        W::LocalSet(COUNT),
    ]);
    write(base, SCRATCH, COUNT, linker, code)?;
    code.extend([W::Return, W::End]);
    write_positive(base, SCRATCH, COUNT, linker, code)?;
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(8),
        W::ArrayNewDefault(array),
        W::LocalSet(SCRATCH),
        W::I32Const(0),
        W::LocalSet(COUNT),
    ]);
    trailer(class, base, array, [SCRATCH, COUNT, VALUE], linker, code)?;
    field(base, OUT, 0, code);
    code.extend([
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(OUTPUT, "write", "([B)V", linker)?),
    ]);
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32];
    if guard {
        finish_cleanup(base, 4, linker, code)?;
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn finish_cleanup<R: Read + Seek>(
    base: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalTee(failure));
    let io = linker.classes.load_builtin(Builtin::IOException);
    linker.type_test(io, code);
    code.push(W::If(BlockType::Empty));
    end_owned(base, linker, code)?;
    code.extend([W::End, W::LocalGet(failure), W::Throw(TAG)]);
    Ok(())
}

fn trailer<R: Read + Seek>(
    class: u32,
    base: u32,
    array: u32,
    [buffer, offset, value]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for field_offset in [0, 4] {
        if field_offset == 0 {
            field(class, CRC, 0, code);
            code.push(W::Call(virtual_call(CHECKSUM, "getValue", "()J", linker)?));
        } else {
            def_call(base, "getBytesRead", "()J", linker, code)?;
        }
        code.extend([W::I32WrapI64, W::LocalSet(value)]);
        for byte in 0..4 {
            code.extend([
                W::LocalGet(buffer),
                cast(array),
                W::LocalGet(offset),
                W::I32Const(field_offset + byte),
                W::I32Add,
                W::LocalGet(value),
                W::I32Const(8 * byte),
                W::I32ShrU,
                W::ArraySet(array),
            ]);
        }
    }
    Ok(())
}

fn close<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(base, CLOSED, 0, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    let finish = virtual_call(STREAM, "finish", "()V", linker)?;
    let close = virtual_call(OUTPUT, "close", "()V", linker)?;
    if linker.classes.target_release() < 25 {
        code.extend([W::LocalGet(0), W::Call(finish)]);
        end_owned(base, linker, code)?;
        field(base, OUT, 0, code);
        code.push(W::Call(close));
        set(base, CLOSED, [W::I32Const(1)], code);
        return Ok(vec![]);
    }
    set(base, CLOSED, [W::I32Const(1)], code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(finish), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(1), W::End]);
    end_owned(base, linker, code)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    field(base, OUT, 0, code);
    code.extend([W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    let io = linker.classes.load_builtin(Builtin::IOException);
    code.push(W::LocalTee(2));
    linker.type_test(io, code);
    code.push(W::LocalGet(1));
    linker.type_test(io, code);
    code.extend([
        W::I32And,
        W::LocalGet(1),
        W::LocalGet(2),
        W::RefEq,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(suppress),
        W::End,
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn end_owned<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(base, OWNED, 0, code);
    code.push(W::If(BlockType::Empty));
    def_call(base, "end", "()V", linker, code)?;
    code.push(W::End);
    Ok(())
}

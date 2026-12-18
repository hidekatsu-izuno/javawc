use std::io::{Read, Seek};

use anyhow::{Result, bail};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, MethodRef, PUBLIC, SYNCHRONIZED};
use crate::wasm::archive_runtime::Import;

use super::super::{
    Body, Value,
    arrays::ARRAY_HEAP,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
};
use super::Table;

pub(in crate::wasm::bytecode) mod byte_array;

const START: u32 = 0;
const POSITION: u32 = 1;
const END: u32 = 2;
const FLAGS: u32 = 3;
const PAYLOAD_KEY: u32 = 4;
const STORED: i32 = 1;
const CLOSED: i32 = 2;
pub(super) const WEB: i32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum StreamMethod {
    NullFactory,
    ByteArrayInit(bool),
    Read,
    ReadArray,
    ReadRange,
    ReadAll,
    ReadN,
    ReadNInto,
    Skip,
    SkipN,
    TransferTo,
    Available,
    Close,
    Mark,
    Reset,
    MarkSupported,
}

impl StreamMethod {
    pub const BYTE_ARRAY_CONSTRUCTORS: [(&'static str, Self); 2] = [
        ("([B)V", Self::ByteArrayInit(false)),
        ("([BII)V", Self::ByteArrayInit(true)),
    ];

    pub fn byte_array(name: &str, descriptor: &str) -> Option<Self> {
        if name == "<init>" {
            return Self::BYTE_ARRAY_CONSTRUCTORS
                .iter()
                .find_map(|&(signature, method)| (signature == descriptor).then_some(method));
        }
        Self::find(name, descriptor).filter(|method| {
            !matches!(method, Self::ReadArray | Self::ReadN | Self::SkipN)
        })
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Some(match (name, descriptor) {
            ("read", "()I") => Self::Read,
            ("read", "([B)I") => Self::ReadArray,
            ("read", "([BII)I") => Self::ReadRange,
            ("readAllBytes", "()[B") => Self::ReadAll,
            ("readNBytes", "(I)[B") => Self::ReadN,
            ("readNBytes", "([BII)I") => Self::ReadNInto,
            ("skip", "(J)J") => Self::Skip,
            ("skipNBytes", "(J)V") => Self::SkipN,
            ("transferTo", "(Ljava/io/OutputStream;)J") => Self::TransferTo,
            ("available", "()I") => Self::Available,
            ("close", "()V") => Self::Close,
            ("mark", "(I)V") => Self::Mark,
            ("reset", "()V") => Self::Reset,
            ("markSupported", "()Z") => Self::MarkSupported,
            _ => return None,
        })
    }

    pub fn since(self) -> u16 {
        match self {
            Self::ReadAll | Self::ReadNInto | Self::TransferTo => 9,
            Self::NullFactory | Self::ReadN => 11,
            Self::SkipN => 12,
            _ => 8,
        }
    }

    pub fn access(self, builtin: Builtin) -> u16 {
        if matches!(self, Self::NullFactory) {
            return PUBLIC | crate::java::classfile::STATIC;
        }
        if builtin == Builtin::ByteArrayInputStream
            && matches!(self, Self::Read | Self::ReadRange | Self::ReadAll | Self::Skip
                | Self::Available | Self::Reset | Self::TransferTo)
        {
            return PUBLIC | SYNCHRONIZED;
        }
        if matches!(builtin, Builtin::Closeable | Builtin::AutoCloseable)
            || builtin == Builtin::InputStream && matches!(self, Self::Read)
        {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        builtin: Builtin,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if matches!(self, Self::NullFactory) {
            code.extend([
                W::StructNewDefault(linker.builtin_instance(Builtin::NullInputStream)),
                W::End,
            ]);
            return Ok(Body::new([], code));
        }
        if builtin == Builtin::NullInputStream {
            return null_input(self, class, linker, code);
        }
        if builtin == Builtin::ByteArrayInputStream {
            return byte_array::emit(self, class, linker, code);
        }
        if builtin == Builtin::WasiInputStream {
            return super::buffered::native(self, class, linker, code);
        }
        if matches!(self, Self::TransferTo) {
            return transfer_to(linker, code);
        }
        if builtin != Builtin::ArchiveInputStream {
            if builtin == Builtin::InputStream && matches!(self, Self::ReadArray | Self::ReadRange)
            {
                return generic_read(self, linker, code);
            }
            if builtin == Builtin::InputStream {
                match self {
                    Self::ReadAll | Self::ReadN => return generic_read_all(self, linker, code),
                    Self::ReadNInto => return generic_read_n_into(linker, code),
                    Self::Skip => return generic_skip(linker, code, 2048),
                    Self::SkipN => return generic_skip_exact(linker, code),
                    _ => {}
                }
            }
            match self {
                Self::Available | Self::MarkSupported => code.push(W::I32Const(0)),
                Self::Close | Self::Mark if builtin == Builtin::InputStream => {}
                Self::Reset => code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IOException),
                )),
                _ => bail!("InputStream method requires an implementation for the concrete stream"),
            }
            code.push(W::End);
            return Ok(Body::new([], code));
        }
        let stream = Stream(class);
        let io = linker.exception(Builtin::IOException);
        let locals = match self {
            Self::Read => {
                stream.read_byte(linker.resource_table()?, io, linker, &mut code);
                vec![ValType::I32, ValType::I64, ValType::I32, ValType::I32]
            }
            Self::ReadArray | Self::ReadRange | Self::ReadNInto => {
                let null = linker.exception(Builtin::NullPointerException);
                let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
                stream.read_buffer(self, linker.resource_table()?, io, null, bounds, &mut code)
            }
            Self::ReadAll | Self::ReadN => {
                let illegal = linker.exception(Builtin::IllegalArgumentException);
                stream.read_array(
                    matches!(self, Self::ReadN),
                    linker.resource_table()?,
                    io,
                    illegal,
                    &mut code,
                )
            }
            Self::Skip | Self::SkipN => {
                let illegal = linker.exception(Builtin::IllegalArgumentException);
                let eof = linker.exception(Builtin::EOFException);
                stream.skip(matches!(self, Self::SkipN), io, illegal, eof, &mut code);
                Vec::new()
            }
            Self::Available => {
                stream.remaining(&mut code);
                Vec::new()
            }
            Self::Close => {
                stream.close(&mut code);
                Vec::new()
            }
            Self::Mark => Vec::new(),
            Self::Reset => {
                code.extend(exceptions::throw_new(io));
                Vec::new()
            }
            Self::MarkSupported => {
                code.push(W::I32Const(0));
                Vec::new()
            }
            Self::NullFactory | Self::TransferTo | Self::ByteArrayInit(_) => {
                unreachable!("transferTo is shared by input stream implementations")
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn range_reader<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    let method = MethodRef {
        class: Builtin::InputStream.name().into(),
        name: "read".into(),
        descriptor: "([BII)I".into(),
    };
    Ok(linker.virtual_call(0, &method, false)?.0)
}

pub(in crate::wasm::bytecode) fn generic_skip<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: Vec<W<'static>>,
    max_buffer: i64,
) -> Result<Body> {
    skip_with_buffer(linker, code, max_buffer, false)
}

pub(in crate::wasm::bytecode) fn line_number_skip<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: Vec<W<'static>>,
) -> Result<Body> {
    // An overriding read(byte[], int, int) can observe the fixed scratch array.
    skip_with_buffer(linker, code, 2048, true)
}

fn skip_with_buffer<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
    max_buffer: i64,
    fixed: bool,
) -> Result<Body> {
    const BUFFER: u32 = 2;
    const REMAINING: u32 = 3;
    const COUNT: u32 = 4;
    let array = linker.classes.load("[B")?;
    let read = range_reader(linker)?;
    let limit = [
        W::LocalGet(REMAINING),
        W::I64Const(max_buffer),
        W::LocalGet(REMAINING),
        W::I64Const(max_buffer),
        W::I64LtU,
        W::Select,
        W::I32WrapI64,
    ];
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalSet(REMAINING),
    ]);
    if fixed {
        code.push(W::I32Const(max_buffer as i32));
    } else {
        code.extend(limit.clone());
    }
    code.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(REMAINING),
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(BUFFER),
        W::I32Const(0),
    ]);
    code.extend(limit);
    code.extend([
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(REMAINING),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalSet(REMAINING),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(REMAINING),
        W::I64Sub,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I64, ValType::I32], code))
}

fn generic_skip_exact<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    use super::super::documents::virtual_call;
    const COUNT: u32 = 2;
    let skip = virtual_call(Builtin::InputStream, "skip", "(J)J", linker)?;
    let read = virtual_call(Builtin::InputStream, "read", "()I", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(skip),
        W::LocalTee(COUNT),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(read),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::EOFException),
    ));
    code.extend([
        W::End,
        W::I64Const(1),
        W::LocalSet(COUNT),
        W::End,
        W::LocalGet(COUNT),
        W::LocalGet(1),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(Builtin::IOException);
    let message = super::super::concat::word("Unable to skip exactly", linker);
    code.extend(exceptions::new_throwable(
        error,
        W::RefNull(super::super::link::NULL_REF),
        W::Call(message),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::LocalGet(COUNT),
        W::I64Sub,
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new([ValType::I64], code))
}

fn generic_read_all<R: Read + Seek>(
    method: StreamMethod,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const BLOCK: i32 = 16 * 1024;
    let finite = matches!(method, StreamMethod::ReadN);
    let chunk = if finite { 2 } else { 1 };
    let buffer = chunk + 1;
    let count = chunk + 2;
    let array = linker.classes.load("[B")?;
    let read = range_reader(linker)?;
    if finite {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
    }
    code.extend([
        W::I32Const(BLOCK),
        W::ArrayNewDefault(array),
        W::LocalSet(chunk),
        W::I32Const(0),
        W::Call(linker.import(Import::DocumentBuffer)),
        W::LocalSet(buffer),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    if finite {
        code.extend([W::LocalGet(1), W::I32Eqz, W::BrIf(1)]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(chunk),
        W::I32Const(0),
        W::I32Const(BLOCK),
    ]);
    if finite {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(1),
            W::I32Const(BLOCK),
            W::I32GtU,
            W::Select,
        ]);
    }
    code.extend([
        W::Call(read),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(buffer),
        W::RefAsNonNull,
        W::LocalGet(chunk),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(count),
        W::Call(linker.import(Import::DocumentAppend)),
    ]);
    if finite {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(count),
            W::I32Sub,
            W::LocalSet(1),
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(buffer),
        W::RefAsNonNull,
        W::LocalGet(chunk),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::Call(linker.import(Import::InputBufferTake)),
        W::End,
    ]);
    Ok(Body::new(
        [
            PAYLOAD,
            ValType::Ref(wasm_encoder::RefType::EXTERNREF),
            ValType::I32,
        ],
        code,
    ))
}

fn generic_read_n_into<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const OFFSET: u32 = 2;
    const LENGTH: u32 = 3;
    const CAPACITY: u32 = 4;
    const TOTAL: u32 = 5;
    const COUNT: u32 = 6;
    let read = range_reader(linker)?;
    buffer_capacity(
        CAPACITY,
        linker.exception(Builtin::NullPointerException),
        &mut code,
    );
    check_buffer(
        OFFSET,
        LENGTH,
        CAPACITY,
        linker.exception(Builtin::IndexOutOfBoundsException),
        &mut code,
    );
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TOTAL),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(OFFSET),
        W::LocalGet(TOTAL),
        W::I32Add,
        W::LocalGet(LENGTH),
        W::LocalGet(TOTAL),
        W::I32Sub,
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(TOTAL),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
        W::End,
    ]);
    Ok(Body::new([ValType::I32; 3], code))
}

pub(super) const TRANSFER: &str = "(Ljava/io/OutputStream;)J";

/// After a buffered prefix has been written, allow the wrapped input to use
/// its own transfer implementation and saturate the combined byte count.
pub(super) fn delegate_transfer<R: Read + Seek>(
    class: u32,
    available: u32,
    count: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::filter::IN;
    use crate::wasm::bytecode::documents::{field, virtual_call};
    exceptions::open_catch(code);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::InputStream,
            "transferTo",
            TRANSFER,
            linker,
        )?),
        W::LocalSet(count),
        W::I64Const(i64::MAX),
        W::LocalGet(count),
        W::LocalGet(available),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalGet(count),
        W::I64Const(i64::MAX),
        W::LocalGet(available),
        W::I64ExtendI32S,
        W::I64Sub,
        W::I64GtS,
        W::Select,
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::ArithmeticException),
        )),
        W::If(BlockType::Empty),
        W::I64Const(i64::MAX),
        W::Return,
        W::End,
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

fn transfer_to<R: Read + Seek>(linker: &mut Linker<R>, mut code: Vec<W<'static>>) -> Result<Body> {
    const BUFFER: u32 = 2;
    const COUNT: u32 = 3;
    const TOTAL: u32 = 4;
    let buffer_size = if linker.classes.target_release() >= 21 {
        16 * 1024
    } else {
        8 * 1024
    };
    let bytes = linker.classes.load("[B")?;
    let mut call = |class: Builtin, name: &str, descriptor: &str| {
        let method = MethodRef {
            class: class.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        };
        linker
            .virtual_call(0, &method, false)
            .map(|(function, _)| function)
    };
    let read = call(Builtin::InputStream, "read", "([BII)I")?;
    let write = call(Builtin::OutputStream, "write", "([BII)V")?;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(crate::wasm::bytecode::concat::word("out", linker)),
        &mut code,
    );
    code.extend([
        W::End,
        W::I32Const(buffer_size),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(BUFFER),
        W::I32Const(0),
        W::I32Const(buffer_size),
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(BUFFER),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(write),
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalTee(TOTAL),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(i64::MAX),
        W::LocalSet(TOTAL),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32, ValType::I64], code))
}

fn generic_read<R: Read + Seek>(
    method: StreamMethod,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let array = linker.classes.load("[B")?;
    let null = linker.exception(Builtin::NullPointerException);
    let stream = Builtin::InputStream.name();
    let method_ref = |descriptor: &str| MethodRef {
        class: stream.into(),
        name: "read".into(),
        descriptor: descriptor.into(),
    };
    if matches!(method, StreamMethod::ReadArray) {
        buffer_capacity(2, null, &mut code);
        let read = linker.virtual_call(0, &method_ref("([BII)I"), false)?.0;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(2),
            W::Call(read),
            W::End,
        ]);
        return Ok(Body::new([ValType::I32], code));
    }
    const OFFSET: u32 = 2;
    const LENGTH: u32 = 3;
    const CAPACITY: u32 = 4;
    const COUNT: u32 = 5;
    const BYTE: u32 = 6;
    const FAILURE: u32 = 7;
    let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
    let io = linker.exception(Builtin::IOException);
    let read = linker.virtual_call(0, &method_ref("()I"), false)?.0;
    buffer_capacity(CAPACITY, null, &mut code);
    check_buffer(OFFSET, LENGTH, CAPACITY, bounds, &mut code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COUNT),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(&mut code);
    code.extend([W::LocalGet(0), W::Call(read), W::LocalSet(BYTE), W::Br(2)]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(BYTE),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::LocalGet(COUNT),
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::Select,
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(OFFSET),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalGet(BYTE),
        W::ArraySet(array),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COUNT),
        W::End,
    ]);
    Ok(Body::new(
        [ValType::I32, ValType::I32, ValType::I32, PAYLOAD],
        code,
    ))
}

struct Stream(u32);

impl Stream {
    fn receiver(&self) -> [W<'static>; 2] {
        [
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(self.0)),
        ]
    }

    fn get(&self, field_index: u32, code: &mut Vec<W<'static>>) {
        code.extend(self.receiver());
        code.push(W::StructGet {
            struct_type_index: self.0,
            field_index,
        });
    }

    fn set(&self, field_index: u32) -> W<'static> {
        W::StructSet {
            struct_type_index: self.0,
            field_index,
        }
    }

    fn remaining(&self, code: &mut Vec<W<'static>>) {
        self.get(END, code);
        self.get(POSITION, code);
        code.push(W::I32Sub);
    }

    fn check_open(&self, io: u32, code: &mut Vec<W<'static>>) {
        self.get(FLAGS, code);
        code.extend([W::I32Const(CLOSED), W::I32Eq, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(io));
        code.push(W::End);
    }

    fn close(&self, code: &mut Vec<W<'static>>) {
        self.get(FLAGS, code);
        code.extend([
            W::I32Const(CLOSED),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(self.receiver());
        self.get(POSITION, code);
        code.push(self.set(END));
        self.mark_closed(code);
        code.push(W::End);
    }

    fn mark_closed(&self, code: &mut Vec<W<'static>>) {
        code.extend(self.receiver());
        self.get(FLAGS, code);
        code.extend([W::I32Const(CLOSED), W::I32Or, self.set(FLAGS)]);
    }

    fn advance(&self, count: u32, code: &mut Vec<W<'static>>) {
        code.extend(self.receiver());
        self.get(POSITION, code);
        code.extend([W::LocalGet(count), W::I32Add, self.set(POSITION)]);
        // OpenJDK's stored-entry stream closes its ZIP handle on exhaustion.
        self.get(FLAGS, code);
        self.remaining(code);
        code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        self.mark_closed(code);
        code.push(W::End);
    }

    fn read_byte<R: Read + Seek>(
        &self,
        table: Table,
        io: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        // Cache immutable bytes by payload key and absolute range, never by
        // stream. No stream is retained, and its cursor only advances by one.
        const WINDOW: i32 = 4096;
        const POS: u32 = 1;
        const KEY: u32 = 2;
        const INDEX: u32 = 3;
        const COUNT: u32 = 4;
        let scratch = linker.global(Value::Ref(table.byte_array));
        let cached_key = linker.global(Value::Long);
        let base = linker.global(Value::Int);
        let valid = linker.global(Value::Int);
        let fill = linker.import(Import::ResourceWindow);
        let array = || {
            [
                W::GlobalGet(scratch),
                W::RefCastNonNull(HeapType::Concrete(table.byte_array)),
            ]
        };

        self.check_open(io, code);
        self.remaining(code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
        self.get(PAYLOAD_KEY, code);
        code.extend([W::LocalSet(KEY)]);
        self.get(POSITION, code);
        code.extend([
            W::LocalTee(POS),
            W::GlobalGet(base),
            W::I32Sub,
            W::LocalTee(INDEX),
            W::GlobalGet(valid),
            W::I32GeU,
            W::LocalGet(KEY),
            W::GlobalGet(cached_key),
            W::I64Ne,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        // A first or nonconsecutive read requests just one byte. Grow the
        // scratch array once the next contiguous byte is actually requested.
        code.extend([
            W::LocalGet(INDEX),
            W::GlobalGet(valid),
            W::I32Eq,
            W::LocalGet(KEY),
            W::GlobalGet(cached_key),
            W::I64Eq,
            W::I32And,
            W::LocalGet(POS),
        ]);
        self.get(START, code);
        code.extend([W::I32GtU, W::I32And, W::If(BlockType::Result(ValType::I32))]);
        self.remaining(code);
        code.extend([
            W::LocalTee(COUNT),
            W::I32Const(WINDOW),
            W::LocalGet(COUNT),
            W::I32Const(WINDOW),
            W::I32LtU,
            W::Select,
            W::Else,
            W::I32Const(1),
            W::End,
            W::LocalSet(COUNT),
            W::I32Const(0),
            W::GlobalSet(valid),
            W::GlobalGet(scratch),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
        ]);
        code.extend(array());
        code.extend([
            W::ArrayLen,
            W::LocalGet(COUNT),
            W::I32LtU,
            W::End,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT),
            W::ArrayNewDefault(table.byte_array),
            W::GlobalSet(scratch),
            W::End,
        ]);
        code.extend(array());
        code.extend([
            W::LocalGet(POS),
            W::LocalGet(COUNT),
            W::LocalGet(KEY),
            W::Call(fill),
            W::GlobalSet(valid),
            W::LocalGet(POS),
            W::GlobalSet(base),
            W::LocalGet(KEY),
            W::GlobalSet(cached_key),
            W::I32Const(0),
            W::LocalSet(INDEX),
            W::End,
            W::I32Const(1),
            W::LocalSet(COUNT),
        ]);
        self.advance(COUNT, code);
        code.extend(array());
        code.extend([W::LocalGet(INDEX), W::ArrayGetU(table.byte_array)]);
    }

    fn read_buffer(
        &self,
        method: StreamMethod,
        table: Table,
        io: u32,
        null: u32,
        bounds: u32,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let n_bytes = matches!(method, StreamMethod::ReadNInto);
        let whole = matches!(method, StreamMethod::ReadArray);
        let locals = if whole {
            vec![ValType::I32; 4]
        } else {
            vec![ValType::I32; 2]
        };
        let (offset, count, capacity, amount) = (2, 3, 4, 5);
        if whole {
            buffer_capacity(capacity, null, code);
            code.extend([W::LocalGet(capacity), W::LocalSet(count)]);
        }
        if n_bytes {
            buffer_capacity(capacity, null, code);
            check_buffer(offset, count, capacity, bounds, code);
            code.extend([W::LocalGet(count), W::I32Eqz]);
            return_if(0, code);
            self.check_open(io, code);
            self.limit(count, amount, code);
        } else {
            self.get(FLAGS, code);
            code.extend([W::I32Const(STORED), W::I32And, W::If(BlockType::Empty)]);
            // A stored ZipFile entry checks EOF before touching the supplied buffer.
            self.remaining(code);
            code.push(W::I32Eqz);
            return_if(-1, code);
            code.extend([W::LocalGet(count), W::I32Const(0), W::I32LeS]);
            return_if(0, code);
            self.limit(count, amount, code);
            if !whole {
                buffer_capacity(capacity, null, code);
                check_buffer(offset, amount, capacity, bounds, code);
            }
            code.push(W::Else);
            self.check_open(io, code);
            if !whole {
                buffer_capacity(capacity, null, code);
                check_buffer(offset, count, capacity, bounds, code);
            }
            code.extend([W::LocalGet(count), W::I32Eqz]);
            return_if(0, code);
            self.remaining(code);
            code.push(W::I32Eqz);
            return_if(-1, code);
            self.limit(count, amount, code);
            code.push(W::End);
        }
        self.copy_bytes(
            table,
            [
                W::LocalGet(1),
                W::RefCastNonNull(HeapType::Concrete(table.byte_array)),
                W::LocalGet(offset),
            ],
            W::LocalGet(amount),
            code,
        );
        self.advance(amount, code);
        code.push(W::LocalGet(amount));
        locals
    }

    fn limit(&self, requested: u32, amount: u32, code: &mut Vec<W<'static>>) {
        self.remaining(code);
        code.extend([
            W::LocalTee(amount),
            W::LocalGet(requested),
            W::LocalGet(amount),
            W::LocalGet(requested),
            W::I32LtU,
            W::Select,
            W::LocalSet(amount),
        ]);
    }

    fn read_array(
        &self,
        limited: bool,
        table: Table,
        io: u32,
        illegal: u32,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let amount = if limited { 2 } else { 1 };
        if limited {
            super::super::arrays::check_negative(1, illegal, code);
        }
        self.check_open(io, code);
        if limited {
            self.limit(1, amount, code);
        } else {
            self.remaining(code);
            code.push(W::LocalSet(amount));
        }
        self.get(POSITION, code);
        code.push(W::LocalGet(amount));
        self.get(PAYLOAD_KEY, code);
        table.read_bytes(code);
        self.advance(amount, code);
        vec![ValType::I32]
    }

    fn copy_bytes(
        &self,
        table: Table,
        destination: [W<'static>; 3],
        count: W<'static>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend(destination);
        self.get(POSITION, code);
        code.push(count);
        self.get(PAYLOAD_KEY, code);
        code.push(W::Call(table.copy));
    }

    fn skip(&self, exact: bool, io: u32, illegal: u32, eof: u32, code: &mut Vec<W<'static>>) {
        if exact {
            code.extend([
                W::LocalGet(1),
                W::I64Const(0),
                W::I64LeS,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
        } else {
            self.get(FLAGS, code);
            code.extend([
                W::I32Const(STORED),
                W::I32And,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::I64Const(0),
                W::I64LtS,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(illegal));
            code.extend([W::End, W::End]);
        }
        self.check_open(io, code);
        self.remaining(code);
        code.extend([
            W::I64ExtendI32U,
            W::LocalGet(1),
            W::I64LtS,
            W::If(BlockType::Empty),
        ]);
        if exact {
            code.extend(self.receiver());
            self.get(END, code);
            code.push(self.set(POSITION));
            code.extend(exceptions::throw_new(eof));
        } else {
            self.remaining(code);
            code.extend([W::I64ExtendI32U, W::LocalSet(1)]);
        }
        code.push(W::End);
        if !exact {
            self.get(START, code);
            self.get(POSITION, code);
            code.extend([
                W::I32Sub,
                W::I64ExtendI32S,
                W::LocalGet(1),
                W::I64GtS,
                W::If(BlockType::Empty),
            ]);
            self.get(START, code);
            self.get(POSITION, code);
            code.extend([W::I32Sub, W::I64ExtendI32S, W::LocalSet(1), W::End]);
        }
        code.extend(self.receiver());
        self.get(POSITION, code);
        code.extend([W::LocalGet(1), W::I32WrapI64, W::I32Add, self.set(POSITION)]);
        self.get(FLAGS, code);
        self.remaining(code);
        code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        self.mark_closed(code);
        code.push(W::End);
        if !exact {
            code.push(W::LocalGet(1));
        }
    }
}

fn return_if(value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(value),
        W::Return,
        W::End,
    ]);
}

pub(in crate::wasm::bytecode) fn buffer_capacity(
    capacity: u32,
    null: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(1));
    exceptions::check_nonnull(code, 1, null);
    code.extend([
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalSet(capacity),
    ]);
}

pub(in crate::wasm::bytecode) fn check_buffer(
    offset: u32,
    count: u32,
    capacity: u32,
    error: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(offset),
        W::LocalGet(capacity),
        W::I32GtU,
        W::LocalGet(count),
        W::LocalGet(capacity),
        W::LocalGet(offset),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(error));
    code.push(W::End);
}

// The JDK null stream has no backing buffer. Its closed flag belongs to the
// individual instance, and argument checks precede the open-state check.
fn null_input<R: Read + Seek>(
    method: StreamMethod,
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    use crate::wasm::bytecode::{
        concat::word,
        documents::{cast, field, nonnull},
    };
    use StreamMethod::*;
    let mut locals = vec![];
    match method {
        Close => {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                },
                W::End,
            ]);
            return Ok(Body::new([], code));
        }
        ReadRange | ReadNInto => {
            locals.push(ValType::I32);
            buffer_capacity(
                4,
                linker.exception(Builtin::NullPointerException),
                &mut code,
            );
            check_buffer(
                2,
                3,
                4,
                linker.exception(Builtin::IndexOutOfBoundsException),
                &mut code,
            );
            if matches!(method, ReadRange) {
                code.extend([
                    W::LocalGet(3),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
        }
        ReadN => {
            code.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::IllegalArgumentException),
                W::Call(word("len < 0", linker)),
                &mut code,
            );
            code.push(W::End);
        }
        TransferTo => nonnull(1, linker, &mut code),
        _ => {}
    }
    field(class, 0, 0, &mut code);
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(word("Stream closed", linker)),
        &mut code,
    );
    code.push(W::End);
    match method {
        Read | ReadRange => code.push(W::I32Const(-1)),
        Available | ReadNInto => code.push(W::I32Const(0)),
        ReadN | ReadAll => code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(linker.classes.load("[B")?),
        ]),
        TransferTo | Skip => code.push(W::I64Const(0)),
        SkipN => {
            code.extend([
                W::LocalGet(1),
                W::I64Const(0),
                W::I64GtS,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::EOFException),
            ));
            code.push(W::End);
        }
        _ => unreachable!("inherited InputStream method"),
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}

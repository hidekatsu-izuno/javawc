//! Buffered Java input streams, including the WASI-backed System.in.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PUBLIC, SYNCHRONIZED};
use crate::wasm::archive_runtime::Import;

use super::{StreamMethod, buffer_capacity, check_buffer, filter::IN};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    arrays::ARRAY_HEAP,
    documents::{field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

const SIZE: i32 = 8192;
pub(in crate::wasm::bytecode) const BUFFER: u32 = 1;
pub(in crate::wasm::bytecode) const POSITION: u32 = 2;
pub(in crate::wasm::bytecode) const COUNT: u32 = 3;
pub(in crate::wasm::bytecode) const MARK: u32 = 4;
pub(in crate::wasm::bytecode) const MARK_LIMIT: u32 = 5;
const READ_RANGE: &str = "([BII)I";
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

/// Wrap the input on the stack with the default Java buffer and no mark.
pub(super) fn wrap(stream: u32, bytes: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(SIZE),
        W::ArrayNewDefault(bytes),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(-1),
        W::I32Const(0),
        W::StructNew(stream),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct InputField {
    pub index: u32,
    initialized: u32,
    stream: u32,
    wasi: u32,
    bytes: u32,
}

impl InputField {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let input = linker.classes.load_builtin(Builtin::InputStream);
        Ok(Self {
            index: linker.builtin_global("java/lang/System/in", Value::Ref(input)),
            initialized: linker.builtin_global("java/lang/System/in-initialized", Value::Int),
            stream: linker.builtin_instance(Builtin::BufferedInputStream),
            wasi: linker.builtin_instance(Builtin::WasiInputStream),
            bytes: linker.classes.load("[B")?,
        })
    }

    pub fn initialize(self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.initialized),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(self.wasi),
        ]);
        wrap(self.stream, self.bytes, code);
        code.extend([
            W::GlobalSet(self.index),
            W::I32Const(1),
            W::GlobalSet(self.initialized),
            W::End,
        ]);
    }

    pub fn replace(self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(0),
            W::GlobalSet(self.index),
            W::I32Const(1),
            W::GlobalSet(self.initialized),
        ]);
    }
}

pub(in crate::wasm::bytecode) fn native_method(
    name: &str,
    descriptor: &str,
) -> Option<StreamMethod> {
    StreamMethod::find(name, descriptor).filter(|method| {
        matches!(
            method,
            StreamMethod::Read | StreamMethod::ReadRange | StreamMethod::Close
        )
    })
}

pub(super) fn native<R: Read + Seek>(
    method: StreamMethod,
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    if matches!(method, StreamMethod::Close) {
        put(class, 0, W::I32Const(1), &mut code);
        code.extend([W::Call(linker.import(Import::SystemInputClose)), W::End]);
        return Ok(Body::new([], code));
    }
    field(class, 0, 0, &mut code);
    throw_if(Builtin::IOException, "Stream closed", linker, &mut code);
    let range = matches!(method, StreamMethod::ReadRange);
    let result = if range { 4 } else { 1 };
    if range {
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
        code.extend([
            W::LocalGet(1),
            W::RefCastNonNull(ARRAY_HEAP),
            W::LocalGet(2),
            W::LocalGet(3),
        ]);
    } else {
        code.extend([W::RefNull(ARRAY_HEAP), W::I32Const(0), W::I32Const(1)]);
    }
    code.extend([
        W::Call(linker.import(Import::SystemInputRead)),
        W::LocalTee(result),
        W::I32Const(-2),
        W::I32Eq,
    ]);
    throw_if(
        Builtin::IOException,
        "Standard input read failed",
        linker,
        &mut code,
    );
    code.extend([W::LocalGet(result), W::End]);
    Ok(Body::new([ValType::I32], code))
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Read,
    ReadRange,
    Skip,
    Available,
    Mark,
    Reset,
    MarkSupported,
    Close,
    Transfer,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/io/InputStream;)V", Self::Init(false)),
        ("<init>", "(Ljava/io/InputStream;I)V", Self::Init(true)),
        ("read", "()I", Self::Read),
        ("read", READ_RANGE, Self::ReadRange),
        ("skip", "(J)J", Self::Skip),
        ("available", "()I", Self::Available),
        ("mark", "(I)V", Self::Mark),
        ("reset", "()V", Self::Reset),
        ("markSupported", "()Z", Self::MarkSupported),
        ("close", "()V", Self::Close),
        ("transferTo", super::stream::TRANSFER, Self::Transfer),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, result)| {
                (method == name && signature == descriptor).then_some(result)
            })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Transfer) {
            21
        } else {
            8
        }
    }

    pub fn access(self, release: u16) -> u16 {
        let synchronized = !matches!(self, Self::Init(_) | Self::MarkSupported | Self::Close)
            && !(21..=23).contains(&release);
        PUBLIC | if synchronized { SYNCHRONIZED } else { 0 }
    }

    pub fn emit<R: Read + Seek>(
        self,
        stream: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let bytes = linker.classes.load("[B")?;
        if matches!(self, Self::Transfer) {
            code.extend([W::LocalGet(1), W::RefIsNull]);
            throw_if(Builtin::NullPointerException, "out", linker, &mut code);
        }
        if !matches!(
            self,
            Self::Init(_) | Self::Mark | Self::MarkSupported | Self::Close
        ) {
            let open = if matches!(self, Self::Available) {
                IN
            } else {
                BUFFER
            };
            field(stream, open, 0, &mut code);
            code.push(W::RefIsNull);
            throw_if(Builtin::IOException, "Stream closed", linker, &mut code);
        }
        let locals = match self {
            Self::Init(size) => {
                if size {
                    code.extend([W::LocalGet(2), W::I32Const(0), W::I32LeS]);
                    throw_if(
                        Builtin::IllegalArgumentException,
                        "Buffer size <= 0",
                        linker,
                        &mut code,
                    );
                }
                code.extend([
                    W::LocalGet(0),
                    cast(stream),
                    if size {
                        W::LocalGet(2)
                    } else {
                        W::I32Const(SIZE)
                    },
                    W::ArrayNewDefault(bytes),
                    W::StructSet {
                        struct_type_index: stream,
                        field_index: BUFFER,
                    },
                ]);
                put(stream, IN, W::LocalGet(1), &mut code);
                put(stream, MARK, W::I32Const(-1), &mut code);
                vec![]
            }
            Self::Read => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.fill_input_buffer()),
                    W::I32Eqz,
                ]);
                return_if(-1, &mut code);
                field(stream, POSITION, 0, &mut code);
                code.push(W::LocalSet(1));
                advance(stream, W::I32Const(1), &mut code);
                code.push(W::LocalGet(1));
                array_contents(stream, bytes, &mut code);
                code.extend([W::ArrayLen, W::I32GeU, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                ));
                code.push(W::End);
                array_contents(stream, bytes, &mut code);
                code.extend([W::LocalGet(1), W::ArrayGetU(bytes)]);
                vec![ValType::I32]
            }
            Self::ReadRange => read_range(stream, bytes, linker, &mut code)?,
            Self::Transfer => transfer(stream, bytes, linker, &mut code)?,
            Self::Skip => skip(stream, linker, &mut code)?,
            Self::Available => available(stream, linker, &mut code)?,
            Self::Mark => {
                put(stream, MARK_LIMIT, W::LocalGet(1), &mut code);
                put_with(stream, MARK, &mut code, |code| {
                    field(stream, POSITION, 0, code)
                });
                vec![]
            }
            Self::Reset => {
                field(stream, MARK, 0, &mut code);
                code.extend([W::LocalTee(1), W::I32Const(0), W::I32LtS]);
                throw_if(
                    Builtin::IOException,
                    "Resetting to invalid mark",
                    linker,
                    &mut code,
                );
                put(stream, POSITION, W::LocalGet(1), &mut code);
                vec![ValType::I32]
            }
            Self::MarkSupported => {
                code.push(W::I32Const(1));
                vec![]
            }
            Self::Close => {
                field(stream, BUFFER, 0, &mut code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                put(stream, BUFFER, W::RefNull(NULL_REF), &mut code);
                field(stream, IN, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                put(stream, IN, W::RefNull(NULL_REF), &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::InputStream, "close", "()V", linker)?),
                ]);
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

/// Returns the number of bytes now available in the buffer, or zero at EOF.
pub(in crate::wasm::bytecode) fn fill<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const ARRAY: u32 = 1;
    const CAPACITY: u32 = 2;
    const CURSOR: u32 = 3;
    const MARKED: u32 = 4;
    const LIMIT: u32 = 5;
    const READ: u32 = 6;
    const GROWN: u32 = 7;
    let stream = linker.classes.load_builtin(Builtin::BufferedInputStream);
    let bytes = linker.classes.load("[B")?;
    let mut code = Vec::new();
    remaining(stream, &mut code);
    code.extend([
        W::LocalTee(READ),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(READ),
        W::Return,
        W::End,
    ]);
    array_contents(stream, bytes, &mut code);
    code.extend([
        W::LocalTee(ARRAY),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(CAPACITY),
    ]);
    field(stream, POSITION, 0, &mut code);
    code.push(W::LocalSet(CURSOR));
    field(stream, MARK, 0, &mut code);
    code.extend([W::LocalSet(MARKED), W::Block(BlockType::Empty)]);
    code.extend([
        W::LocalGet(MARKED),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::I32Const(0), W::LocalSet(CURSOR), W::Br(1), W::End]);
    code.extend([
        W::LocalGet(CURSOR),
        W::LocalGet(CAPACITY),
        W::I32LtU,
        W::BrIf(0),
    ]);
    code.extend([W::LocalGet(MARKED), W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(CURSOR),
        W::LocalGet(MARKED),
        W::I32Sub,
        W::LocalSet(READ),
    ]);
    check_buffer(
        MARKED,
        READ,
        CAPACITY,
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        &mut code,
    );
    code.extend([
        W::LocalGet(ARRAY),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(ARRAY),
        cast(bytes),
        W::LocalGet(MARKED),
        W::LocalGet(READ),
        W::LocalTee(CURSOR),
        copy(bytes),
    ]);
    put(stream, MARK, W::I32Const(0), &mut code);
    code.extend([W::Br(1), W::End]);
    field(stream, MARK_LIMIT, 0, &mut code);
    code.extend([
        W::LocalTee(LIMIT),
        W::LocalGet(CAPACITY),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(CURSOR),
    ]);
    put(stream, MARK, W::I32Const(-1), &mut code);
    code.extend([W::Br(1), W::End]);
    code.extend([
        W::LocalGet(CURSOR),
        W::LocalGet(CAPACITY),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.push(W::End);
    // Cap the size increase before adding it to avoid signed overflow.
    code.extend([
        W::LocalGet(LIMIT),
        W::LocalGet(CAPACITY),
        W::I32Sub,
        W::LocalSet(READ),
        W::LocalGet(CAPACITY),
    ]);
    min_i32(READ, CAPACITY, &mut code);
    code.extend([
        W::I32Add,
        W::LocalTee(CAPACITY),
        W::ArrayNewDefault(bytes),
        W::LocalSet(GROWN),
        W::LocalGet(GROWN),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(ARRAY),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(CURSOR),
        copy(bytes),
        W::LocalGet(GROWN),
        W::LocalSet(ARRAY),
    ]);
    put(stream, BUFFER, W::LocalGet(ARRAY), &mut code);
    code.push(W::End);
    put(stream, POSITION, W::LocalGet(CURSOR), &mut code);
    put(stream, COUNT, W::LocalGet(CURSOR), &mut code);
    field(stream, IN, 0, &mut code);
    code.push(W::RefIsNull);
    throw_if(Builtin::IOException, "Stream closed", linker, &mut code);
    field(stream, IN, 0, &mut code);
    code.extend([
        W::LocalGet(ARRAY),
        W::LocalGet(CURSOR),
        W::LocalGet(CAPACITY),
        W::LocalGet(CURSOR),
        W::I32Sub,
        W::Call(virtual_call(
            Builtin::InputStream,
            "read",
            READ_RANGE,
            linker,
        )?),
        W::LocalTee(READ),
        W::I32Const(0),
        W::I32LeS,
    ]);
    return_if(0, &mut code);
    put_with(stream, COUNT, &mut code, |code| {
        code.extend([W::LocalGet(CURSOR), W::LocalGet(READ), W::I32Add]);
    });
    code.extend([W::LocalGet(READ), W::End]);
    let signature = Signature {
        params: vec![Value::Ref(stream)],
        result: Some(Value::Int),
    };
    Ok((
        signature,
        Body::new(
            [
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

fn transfer<R: Read + Seek>(
    stream: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::java::classfile::MethodRef;
    use crate::wasm::bytecode::{documents, filesystem};
    const AVAILABLE: u32 = 2;
    const SCRATCH: u32 = 3;
    const COUNT_OUT: u32 = 4;
    const FAILURE: u32 = 5;
    let base = MethodRef {
        class: Builtin::InputStream.name().into(),
        name: "transferTo".into(),
        descriptor: super::stream::TRANSFER.into(),
    };
    // The generic loop must see subclass overrides and preserve a live mark.
    field(stream, MARK, 0, code);
    code.extend([
        W::I32Const(-1),
        W::I32Ne,
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(stream).1),
        W::RefEq,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.special_call(stream, &base, false)?.0),
        W::Return,
        W::End,
    ]);
    remaining(stream, code);
    code.extend([
        W::LocalTee(AVAILABLE),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    let trusted = linker.classes.target_release() >= 25;
    if trusted {
        code.extend([
            W::LocalGet(1),
            W::Call(linker.object_class_function()),
            W::LocalSet(SCRATCH),
        ]);
        for (i, class) in [
            Builtin::Document(documents::Class::ByteArrayOutput),
            Builtin::NioPath(filesystem::path::Class::FileOutput),
            Builtin::Document(documents::Class::PipedOutputStream),
        ]
        .into_iter()
        .enumerate()
        {
            let class = linker.classes.load_builtin(class);
            code.extend([
                W::LocalGet(SCRATCH),
                W::Call(linker.class_mirror(class).1),
                W::RefEq,
            ]);
            if i != 0 {
                code.push(W::I32Or);
            }
        }
        code.extend([W::If(BlockType::Empty), W::LocalGet(1)]);
        array_contents(stream, bytes, code);
        field(stream, POSITION, 0, code);
        code.extend([
            W::LocalGet(AVAILABLE),
            W::Call(virtual_call(
                Builtin::OutputStream,
                "write",
                "([BII)V",
                linker,
            )?),
            W::Else,
        ]);
    }
    // Never expose consumed bytes or let arbitrary sinks mutate our buffer.
    code.extend([
        W::LocalGet(AVAILABLE),
        W::ArrayNewDefault(bytes),
        W::LocalTee(SCRATCH),
        cast(bytes),
        W::I32Const(0),
    ]);
    array_contents(stream, bytes, code);
    field(stream, POSITION, 0, code);
    code.extend([
        W::LocalGet(AVAILABLE),
        copy(bytes),
        W::LocalGet(1),
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(
            Builtin::OutputStream,
            "write",
            "([B)V",
            linker,
        )?),
    ]);
    if trusted {
        code.push(W::End);
    }
    put_with(stream, POSITION, code, |code| field(stream, COUNT, 0, code));
    code.push(W::End);
    // A sink can close the stream while consuming the prefix.
    field(stream, IN, 0, code);
    code.push(W::RefIsNull);
    throw_if(Builtin::IOException, "Stream closed", linker, code);
    super::stream::delegate_transfer(stream, AVAILABLE, COUNT_OUT, FAILURE, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD, ValType::I64, PAYLOAD])
}

fn read_range<R: Read + Seek>(
    stream: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const AVAILABLE: u32 = 4;
    const READ: u32 = 5;
    const CHUNK: u32 = 6;
    const CURSOR: u32 = 7;
    buffer_capacity(
        AVAILABLE,
        linker.exception(Builtin::NullPointerException),
        code,
    );
    check_buffer(
        2,
        3,
        AVAILABLE,
        linker.exception(Builtin::IndexOutOfBoundsException),
        code,
    );
    code.extend([W::LocalGet(3), W::I32Eqz]);
    return_if(0, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    // With an empty buffer and no mark a large read can go straight to
    // the caller's array. This also preserves the wrapped stream's read sizes.
    remaining(stream, code);
    code.extend([W::I32Const(0), W::I32LeS]);
    field(stream, MARK, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32LtS,
        W::I32And,
        W::LocalGet(3),
        W::LocalGet(READ),
        W::I32Sub,
        W::LocalTee(CHUNK),
    ]);
    array_contents(stream, bytes, code);
    code.extend([W::ArrayLen, W::I32GeU, W::I32And, W::If(BlockType::Empty)]);
    field(stream, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(READ),
        W::I32Add,
        W::LocalGet(CHUNK),
        W::Call(virtual_call(
            Builtin::InputStream,
            "read",
            READ_RANGE,
            linker,
        )?),
        W::LocalTee(CHUNK),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(3),
        W::Br(1),
        W::End,
        W::LocalGet(0),
        W::Call(linker.fill_input_buffer()),
        W::LocalTee(AVAILABLE),
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(3),
        W::LocalGet(READ),
        W::I32Sub,
        W::LocalSet(CHUNK),
    ]);
    min_i32(CHUNK, AVAILABLE, code);
    code.push(W::LocalSet(CHUNK));
    field(stream, POSITION, 0, code);
    code.push(W::LocalSet(CURSOR));
    array_contents(stream, bytes, code);
    code.extend([W::ArrayLen, W::LocalSet(AVAILABLE)]);
    check_buffer(
        CURSOR,
        CHUNK,
        AVAILABLE,
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        code,
    );
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(READ),
        W::I32Add,
    ]);
    array_contents(stream, bytes, code);
    code.extend([W::LocalGet(CURSOR), W::LocalGet(CHUNK), copy(bytes)]);
    advance(stream, W::LocalGet(CHUNK), code);
    code.extend([
        W::End,
        W::LocalGet(READ),
        W::LocalGet(CHUNK),
        W::I32Add,
        W::LocalTee(READ),
        W::LocalGet(3),
        W::I32Eq,
        W::BrIf(1),
    ]);
    field(stream, IN, 0, code);
    code.extend([
        W::Call(virtual_call(
            Builtin::InputStream,
            "available",
            "()I",
            linker,
        )?),
        W::I32Const(0),
        W::I32GtS,
        W::BrIf(0),
        W::End,
        W::End,
        W::I32Const(-1),
        W::LocalGet(READ),
        W::LocalGet(READ),
        W::I32Eqz,
        W::Select,
    ]);
    Ok(vec![ValType::I32; 4])
}

fn skip<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const AVAILABLE: u32 = 2;
    const SKIPPED: u32 = 3;
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    remaining(stream, code);
    code.extend([W::LocalTee(AVAILABLE), W::I32Eqz, W::If(BlockType::Empty)]);
    field(stream, MARK, 0, code);
    code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
    field(stream, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::InputStream, "skip", "(J)J", linker)?),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(linker.fill_input_buffer()),
        W::LocalSet(AVAILABLE),
        W::End,
        W::LocalGet(1),
        W::LocalGet(AVAILABLE),
        W::I64ExtendI32U,
        W::LocalGet(1),
        W::LocalGet(AVAILABLE),
        W::I64ExtendI32U,
        W::I64LtU,
        W::Select,
        W::I32WrapI64,
    ]);
    code.push(W::LocalSet(SKIPPED));
    advance(stream, W::LocalGet(SKIPPED), code);
    code.extend([W::LocalGet(SKIPPED), W::I64ExtendI32U]);
    Ok(vec![ValType::I32; 2])
}

fn available<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUFFERED: u32 = 1;
    const UNDERLYING: u32 = 2;
    const MAX_UNDERLYING: u32 = 3;
    remaining(stream, code);
    code.push(W::LocalSet(BUFFERED));
    field(stream, IN, 0, code);
    code.extend([
        W::Call(virtual_call(
            Builtin::InputStream,
            "available",
            "()I",
            linker,
        )?),
        W::LocalSet(UNDERLYING),
        W::I32Const(i32::MAX),
        W::LocalGet(BUFFERED),
        W::I32Sub,
        W::LocalSet(MAX_UNDERLYING),
    ]);
    min_i32(UNDERLYING, MAX_UNDERLYING, code);
    code.extend([W::LocalGet(BUFFERED), W::I32Add]);
    Ok(vec![ValType::I32; 3])
}

fn array_contents(stream: u32, bytes: u32, code: &mut Vec<W<'static>>) {
    field(stream, BUFFER, 0, code);
    code.push(cast(bytes));
}

fn remaining(stream: u32, code: &mut Vec<W<'static>>) {
    field(stream, COUNT, 0, code);
    field(stream, POSITION, 0, code);
    code.push(W::I32Sub);
}

fn advance(stream: u32, count: W<'static>, code: &mut Vec<W<'static>>) {
    put_with(stream, POSITION, code, |code| {
        field(stream, POSITION, 0, code);
        code.extend([count, W::I32Add]);
    });
}

fn put(stream: u32, member: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    put_with(stream, member, code, |code| code.push(value));
}

fn put_with(
    stream: u32,
    member: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([W::LocalGet(0), cast(stream)]);
    value(code);
    code.push(W::StructSet {
        struct_type_index: stream,
        field_index: member,
    });
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn copy(bytes: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: bytes,
        array_type_index_src: bytes,
    }
}

fn min_i32(left: u32, right: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(left),
        W::LocalGet(right),
        W::LocalGet(left),
        W::LocalGet(right),
        W::I32LtS,
        W::Select,
    ]);
}

fn return_if(value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(value),
        W::Return,
        W::End,
    ]);
}

fn throw_if<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    let message = linker
        .string_literal(&message.encode_utf16().collect::<Vec<_>>())
        .1;
    exceptions::throw_new_with_message(linker.exception(exception), W::Call(message), code);
    code.push(W::End);
}

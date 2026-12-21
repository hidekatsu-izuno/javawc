//! In-memory Pipe, Pipe.SourceChannel and Pipe.SinkChannel with Selector support.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{
        Body,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{Builtin, PAYLOAD},
        filesystem::path::{
            Class,
            channel::{
                BYTES, FULL_VECTOR, Kind as ChannelKind, VECTOR, check_destination,
                check_interrupted, check_open,
            },
            output,
        },
        link::{Linker, NULL_REF},
        nio,
    },
};

use super::{BLOCKING, Kind, builtin, cast_heap, poll, provider, vector_bounds};

const PIPE_RESULT: &str = "()Ljava/nio/channels/Pipe;";
const SOURCE_RESULT: &str = "()Ljava/nio/channels/Pipe$SourceChannel;";
const SINK_RESULT: &str = "()Ljava/nio/channels/Pipe$SinkChannel;";
const PROVIDER_INIT: &str = "(Ljava/nio/channels/spi/SelectorProvider;)V";

const PIPE_SOURCE: u32 = 0;
const PIPE_SINK: u32 = 1;
const CHANNEL_BUFFER: u32 = 5;

const BUF_DATA: u32 = 0;
const BUF_HEAD: u32 = 1;
const BUF_TAIL: u32 = 2;
const BUF_SINK_CLOSED: u32 = 3;
const BUF_SOURCE_CLOSED: u32 = 4;

pub(super) const PIPE_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];
pub(super) const ENDPOINT_FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const BUFFER_FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    InitPipe,
    InitEndpoint,
    Abstract,
    Open,
    Endpoint(bool),
    ValidOps(bool),
    Close(bool),
    Configure,
    Read,
    Write,
    Vector(bool),
    FullVector(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Kind::Pipe)), "<init>", "()V") => Self::InitPipe,
        (Class::Channel(ChannelKind::Socket(Kind::Pipe)), "source", SOURCE_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Pipe)), "sink", SINK_RESULT) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Kind::Pipe)), "open", PIPE_RESULT) => Self::Open,
        (Class::Channel(ChannelKind::Socket(Kind::NativePipe)), "source", SOURCE_RESULT) => Self::Endpoint(false),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipe)), "sink", SINK_RESULT) => Self::Endpoint(true),
        (Class::Channel(ChannelKind::Socket(Kind::PipeSource | Kind::PipeSink)), "<init>", PROVIDER_INIT) => Self::InitEndpoint,
        (Class::Channel(ChannelKind::Socket(Kind::PipeSource)), "validOps", "()I") => Self::ValidOps(false),
        (Class::Channel(ChannelKind::Socket(Kind::PipeSink)), "validOps", "()I") => Self::ValidOps(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSource)), "implCloseSelectableChannel", "()V") => Self::Close(false),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSink)), "implCloseSelectableChannel", "()V") => Self::Close(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSource | Kind::NativePipeSink)), "implConfigureBlocking", "(Z)V") => Self::Configure,
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSource)), "read", BYTES) => Self::Read,
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSource)), "read", VECTOR) => Self::Vector(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSource)), "read", FULL_VECTOR) => Self::FullVector(true),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSink)), "write", BYTES) => Self::Write,
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSink)), "write", VECTOR) => Self::Vector(false),
        (Class::Channel(ChannelKind::Socket(Kind::NativePipeSink)), "write", FULL_VECTOR) => Self::FullVector(false),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::InitPipe | Self::InitEndpoint | Self::Close(_) | Self::Configure => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Open => PUBLIC | STATIC,
            Self::ValidOps(_) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::InitPipe | Self::Configure => Vec::new(),
            Self::InitEndpoint => {
                super::init_abstract_selectable(linker, &mut code)?;
                Vec::new()
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Open => {
                provider::selector_provider(linker, &mut code)?;
                code.push(W::Call(virtual_call(
                    builtin(Kind::SelectorProvider),
                    "openPipe",
                    PIPE_RESULT,
                    linker,
                )?));
                Vec::new()
            }
            Self::Endpoint(sink) => {
                let pipe = linker.classes.load_builtin(builtin(Kind::NativePipe));
                field(pipe, if sink { PIPE_SINK } else { PIPE_SOURCE }, 0, &mut code);
                Vec::new()
            }
            Self::ValidOps(sink) => {
                code.push(W::I32Const(if sink { 4 } else { 1 }));
                Vec::new()
            }
            Self::Close(sink) => {
                let channel = linker.classes.load_builtin(builtin(if sink {
                    Kind::NativePipeSink
                } else {
                    Kind::NativePipeSource
                }));
                let buf = linker.classes.load_builtin(builtin(Kind::PipeBuffer));
                field(channel, CHANNEL_BUFFER, 0, &mut code);
                code.extend([
                    cast(buf),
                    W::I32Const(1),
                    W::StructSet {
                        struct_type_index: buf,
                        field_index: if sink {
                            BUF_SINK_CLOSED
                        } else {
                            BUF_SOURCE_CLOSED
                        },
                    },
                ]);
                Vec::new()
            }
            Self::Read => emit_read(linker, &mut code)?,
            Self::Write => emit_write(linker, &mut code)?,
            Self::Vector(read) => emit_vector(read, linker, &mut code)?,
            Self::FullVector(read) => {
                nonnull(1, linker, &mut code);
                let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
                let target = if read {
                    builtin(Kind::PipeSource)
                } else {
                    builtin(Kind::PipeSink)
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(virtual_call(
                        target,
                        if read { "read" } else { "write" },
                        VECTOR,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn open_for_provider<R: Read + Seek>(
    provider_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUFFER: u32 = 1;
    const SOURCE: u32 = 2;
    const SINK: u32 = 3;
    let bytes = linker.classes.load("[B")?;
    let buf = linker.builtin_instance(builtin(Kind::PipeBuffer));
    let source = linker.builtin_instance(builtin(Kind::NativePipeSource));
    let sink = linker.builtin_instance(builtin(Kind::NativePipeSink));
    let pipe = linker.builtin_instance(builtin(Kind::NativePipe));
    code.extend([
        W::I32Const(4096),
        W::ArrayNewDefault(bytes),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(buf),
        W::LocalSet(BUFFER),
        W::I32Const(0),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::LocalGet(provider_local),
        W::RefNull(NULL_REF),
        W::LocalGet(BUFFER),
        W::StructNew(source),
        W::LocalSet(SOURCE),
        W::I32Const(0),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::LocalGet(provider_local),
        W::RefNull(NULL_REF),
        W::LocalGet(BUFFER),
        W::StructNew(sink),
        W::LocalSet(SINK),
        W::LocalGet(SOURCE),
        W::LocalGet(SINK),
        W::StructNew(pipe),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD])
}

fn emit_read<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const REM: u32 = 2;
    const BUF: u32 = 3;
    const AVAIL: u32 = 4;
    const COUNT: u32 = 5;
    const NEW_HEAD: u32 = 6;
    let class = linker.classes.load_builtin(builtin(Kind::NativePipeSource));
    let buf = linker.classes.load_builtin(builtin(Kind::PipeBuffer));
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    check_destination(layout, 1, linker, code);
    check_open(linker, code);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(REM),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, CHANNEL_BUFFER, 0, code);
    code.extend([
        W::LocalSet(BUF),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(buf, BUF_TAIL, BUF, code);
    field(buf, BUF_HEAD, BUF, code);
    code.extend([
        W::I32Sub,
        W::LocalTee(AVAIL),
        W::I32Const(0),
        W::I32GtS,
        W::BrIf(1),
    ]);
    field(buf, BUF_SINK_CLOSED, BUF, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
    field(class, BLOCKING, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    poll(class, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    // count = min(REM, AVAIL)
    code.extend([
        W::LocalGet(REM),
        W::LocalGet(AVAIL),
        W::LocalGet(REM),
        W::LocalGet(AVAIL),
        W::I32LtS,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(1),
    ]);
    field(buf, BUF_DATA, BUF, code);
    field(buf, BUF_HEAD, BUF, code);
    code.extend([
        W::LocalGet(COUNT),
        W::Call(virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "put",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
    ]);
    field(buf, BUF_HEAD, BUF, code);
    code.extend([W::LocalGet(COUNT), W::I32Add, W::LocalTee(NEW_HEAD)]);
    field(buf, BUF_TAIL, BUF, code);
    code.extend([
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BUF),
        cast(buf),
        W::I32Const(0),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_HEAD,
        },
        W::LocalGet(BUF),
        cast(buf),
        W::I32Const(0),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_TAIL,
        },
        W::Else,
        W::LocalGet(BUF),
        cast(buf),
        W::LocalGet(NEW_HEAD),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_HEAD,
        },
        W::End,
        W::LocalGet(COUNT),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn emit_write<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUF: u32 = 2;
    const REM: u32 = 3;
    const DATA: u32 = 4;
    const HEAD: u32 = 5;
    const TAIL: u32 = 6;
    const COUNT: u32 = 7;
    const NEW_CAP: u32 = 8;
    const NEW_DATA: u32 = 9;
    let class = linker.classes.load_builtin(builtin(Kind::NativePipeSink));
    let buf = linker.classes.load_builtin(builtin(Kind::PipeBuffer));
    let bytes = linker.classes.load("[B")?;
    let layout = nio::Layout::load(linker)?;
    nonnull(1, linker, code);
    check_open(linker, code);
    field(class, BLOCKING, 0, code);
    code.push(W::If(BlockType::Empty));
    check_interrupted(linker, code)?;
    code.push(W::End);
    field(class, CHANNEL_BUFFER, 0, code);
    code.push(W::LocalSet(BUF));
    field(buf, BUF_SOURCE_CLOSED, BUF, code);
    code.push(W::If(BlockType::Empty));
    output::throw_message(Builtin::IOException, "Broken pipe", linker, code);
    code.push(W::End);
    layout.remaining(1, code);
    code.extend([
        W::LocalTee(REM),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(buf, BUF_DATA, BUF, code);
    code.push(W::LocalSet(DATA));
    field(buf, BUF_HEAD, BUF, code);
    code.push(W::LocalSet(HEAD));
    field(buf, BUF_TAIL, BUF, code);
    code.push(W::LocalSet(TAIL));
    // If DATA.length - TAIL < REM, compact and grow if needed.
    code.extend([
        W::LocalGet(DATA),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(TAIL),
        W::I32Sub,
        W::LocalGet(REM),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(HEAD),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(TAIL),
        W::LocalGet(HEAD),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(DATA),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(DATA),
        cast(bytes),
        W::LocalGet(HEAD),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::End,
        W::I32Const(0),
        W::LocalSet(HEAD),
        W::LocalGet(COUNT),
        W::LocalSet(TAIL),
        W::LocalGet(BUF),
        cast(buf),
        W::I32Const(0),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_HEAD,
        },
        W::LocalGet(BUF),
        cast(buf),
        W::LocalGet(TAIL),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_TAIL,
        },
        W::End,
        // Check again if we need to grow
        W::LocalGet(DATA),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(TAIL),
        W::I32Sub,
        W::LocalGet(REM),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(TAIL),
        W::LocalGet(REM),
        W::I32Add,
        W::LocalSet(COUNT),
        W::LocalGet(DATA),
        cast(bytes),
        W::ArrayLen,
        W::I32Const(2),
        W::I32Mul,
        W::LocalSet(NEW_CAP),
        W::LocalGet(COUNT),
        W::LocalGet(NEW_CAP),
        W::LocalGet(COUNT),
        W::LocalGet(NEW_CAP),
        W::I32GtS,
        W::Select,
        W::ArrayNewDefault(bytes),
        W::LocalSet(NEW_DATA),
        W::LocalGet(TAIL),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(NEW_DATA),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(DATA),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(TAIL),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::End,
        W::LocalGet(NEW_DATA),
        W::LocalSet(DATA),
        W::LocalGet(BUF),
        cast(buf),
        W::LocalGet(DATA),
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_DATA,
        },
        W::End,
        W::End,
        // Read REM bytes from ByteBuffer into DATA[TAIL..]
        W::LocalGet(1),
        W::LocalGet(DATA),
        W::LocalGet(TAIL),
        W::LocalGet(REM),
        W::Call(virtual_call(
            Builtin::Nio(nio::Class::ByteBuffer),
            "get",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::LocalGet(BUF),
        cast(buf),
        W::LocalGet(TAIL),
        W::LocalGet(REM),
        W::I32Add,
        W::StructSet {
            struct_type_index: buf,
            field_index: BUF_TAIL,
        },
        W::LocalGet(REM),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn emit_vector<R: Read + Seek>(
    read: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const END: u32 = 4;
    const ITEM: u32 = 5;
    const INDEX: u32 = 6;
    const RESULT: u32 = 7;
    const TOTAL: u32 = 8;
    let array = linker.classes.load("[Ljava/nio/ByteBuffer;")?;
    let layout = nio::Layout::load(linker)?;
    vector_bounds(array, linker, code);
    check_open(linker, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(END),
        W::LocalGet(2),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
    ]);
    nonnull(ITEM, linker, code);
    if read {
        check_destination(layout, ITEM, linker, code);
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let single = virtual_call(
        builtin(if read {
            Kind::PipeSource
        } else {
            Kind::PipeSink
        }),
        if read { "read" } else { "write" },
        BYTES,
        linker,
    )?;
    let source_class = linker.classes.load_builtin(builtin(Kind::NativePipeSource));
    let buf_class = linker.classes.load_builtin(builtin(Kind::PipeBuffer));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
    ]);
    layout.remaining(ITEM, code);
    code.extend([W::I32Eqz, W::BrIf(0)]);
    if read {
        // After reading some bytes, don't block waiting for more.
        code.extend([
            W::LocalGet(TOTAL),
            W::I64Const(0),
            W::I64GtS,
            W::If(BlockType::Empty),
        ]);
        field(source_class, CHANNEL_BUFFER, 0, code);
        code.extend([
            cast(buf_class),
            W::StructGet {
                struct_type_index: buf_class,
                field_index: BUF_TAIL,
            },
        ]);
        field(source_class, CHANNEL_BUFFER, 0, code);
        code.extend([
            cast(buf_class),
            W::StructGet {
                struct_type_index: buf_class,
                field_index: BUF_HEAD,
            },
            W::I32Eq,
            W::BrIf(2),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(ITEM),
        W::Call(single),
        W::LocalTee(RESULT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(TOTAL),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::LocalSet(TOTAL),
        W::End,
        W::Br(2),
        W::End,
        W::LocalGet(RESULT),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(TOTAL),
        W::LocalGet(RESULT),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalSet(TOTAL),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ])
}

/// Computes ready ops on the stack for a non-TCP selectable channel (Pipe / Datagram).
pub(super) fn ready_ops<R: Read + Seek>(
    channel_local: u32,
    interest_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let source = linker.classes.load_builtin(builtin(Kind::NativePipeSource));
    let sink = linker.classes.load_builtin(builtin(Kind::NativePipeSink));
    let datagram = linker.classes.load_builtin(builtin(Kind::NativeDatagram));
    let buf = linker.classes.load_builtin(builtin(Kind::PipeBuffer));
    code.extend([
        W::LocalGet(channel_local),
        W::RefTestNonNull(cast_heap(source)),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(interest_local),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(source, CHANNEL_BUFFER, channel_local, code);
    code.extend([
        cast(buf),
        W::StructGet {
            struct_type_index: buf,
            field_index: BUF_TAIL,
        },
    ]);
    field(source, CHANNEL_BUFFER, channel_local, code);
    code.extend([
        cast(buf),
        W::StructGet {
            struct_type_index: buf,
            field_index: BUF_HEAD,
        },
        W::I32GtS,
    ]);
    field(source, CHANNEL_BUFFER, channel_local, code);
    code.extend([
        cast(buf),
        W::StructGet {
            struct_type_index: buf,
            field_index: BUF_SINK_CLOSED,
        },
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::LocalGet(channel_local),
        W::RefTestNonNull(cast_heap(sink)),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(interest_local),
        W::I32Const(4),
        W::I32And,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(sink, CHANNEL_BUFFER, channel_local, code);
    code.extend([
        cast(buf),
        W::StructGet {
            struct_type_index: buf,
            field_index: BUF_SOURCE_CLOSED,
        },
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(4),
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::LocalGet(channel_local),
        W::RefTestNonNull(cast_heap(datagram)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    super::datagram::ready_ops(datagram, channel_local, interest_local, linker, code);
    code.extend([
        W::Else,
        W::I32Const(0),
        W::End,
        W::End,
        W::End,
    ]);
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    (owner == Kind::Pipe.name() && name == "open" && descriptor == PIPE_RESULT)
        .then_some(&["java/io/IOException"])
}

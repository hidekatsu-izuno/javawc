//! NIO buffers and file traversal options for compiled classfiles.

mod access;
mod alignment;
pub(super) mod char_buffer;
pub(super) mod charset_decoder;
pub(super) mod charset_encoder;
pub(super) mod coder_result;
mod custom_coder;
mod integral_buffer;
use integral_buffer::values::Operation as ByteValue;
pub(super) mod mapping;
pub(super) mod primitive;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, PUBLIC, STATIC};

use super::{
    Body,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

const MARK: u32 = 0;
pub(super) const POSITION: u32 = crate::wasm::archive_runtime::BUFFER_POSITION_FIELD;
pub(super) const LIMIT: u32 = 2;
const CAPACITY: u32 = 3;
const CONTENT: u32 = 4;
pub(super) const OFFSET: u32 = 5;
const FLAGS: u32 = 6;
// Only DirectByteBuffer and its read-only subclass carry foreign memory state.
const DIRECT_SCOPE: u32 = 7;
const DIRECT_BASE: u32 = 8;
pub(super) const READ_ONLY: i32 = 1;
pub(super) const DIRECT: i32 = 2;
pub(super) const ATTACHED: i32 = 32;
const LITTLE_ENDIAN: i32 = 4;
pub(super) const SEQUENCE: i32 = 8;
pub(super) const BYTE_BACKED: i32 = integral_buffer::BYTE_BACKED;
pub(super) const BYTE_ORDERS: &[&str] = &["BIG_ENDIAN", "LITTLE_ENDIAN"];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Buffer,
    ByteBuffer,
    HeapByteBuffer,
    HeapByteBufferR,
    MappedByteBuffer,
    MappedStorage,
    DirectByteBuffer,
    DirectByteBufferR,
    CharBuffer,
    HeapCharBuffer,
    HeapCharBufferR,
    StringCharBuffer,
    ShortBuffer,
    HeapShortBuffer,
    HeapShortBufferR,
    ByteBufferAsCharBufferB,
    ByteBufferAsCharBufferL,
    ByteBufferAsCharBufferRB,
    ByteBufferAsCharBufferRL,
    DirectCharBufferU,
    DirectCharBufferS,
    DirectCharBufferRU,
    DirectCharBufferRS,
    ByteBufferAsShortBufferB,
    ByteBufferAsShortBufferL,
    ByteBufferAsShortBufferRB,
    ByteBufferAsShortBufferRL,
    DirectShortBufferU,
    DirectShortBufferS,
    DirectShortBufferRU,
    DirectShortBufferRS,
    FloatBuffer,
    HeapFloatBuffer,
    HeapFloatBufferR,
    ByteBufferAsFloatBufferB,
    ByteBufferAsFloatBufferL,
    ByteBufferAsFloatBufferRB,
    ByteBufferAsFloatBufferRL,
    DirectFloatBufferU,
    DirectFloatBufferS,
    DirectFloatBufferRU,
    DirectFloatBufferRS,
    DoubleBuffer,
    HeapDoubleBuffer,
    HeapDoubleBufferR,
    ByteBufferAsDoubleBufferB,
    ByteBufferAsDoubleBufferL,
    ByteBufferAsDoubleBufferRB,
    ByteBufferAsDoubleBufferRL,
    DirectDoubleBufferU,
    DirectDoubleBufferS,
    DirectDoubleBufferRU,
    DirectDoubleBufferRS,
    IntBuffer,
    HeapIntBuffer,
    HeapIntBufferR,
    ByteBufferAsIntBufferB,
    ByteBufferAsIntBufferL,
    ByteBufferAsIntBufferRB,
    ByteBufferAsIntBufferRL,
    DirectIntBufferU,
    DirectIntBufferS,
    DirectIntBufferRU,
    DirectIntBufferRS,
    LongBuffer,
    HeapLongBuffer,
    HeapLongBufferR,
    ByteBufferAsLongBufferB,
    ByteBufferAsLongBufferL,
    ByteBufferAsLongBufferRB,
    ByteBufferAsLongBufferRL,
    DirectLongBufferU,
    DirectLongBufferS,
    DirectLongBufferRU,
    DirectLongBufferRS,
    Readable,
    ByteOrder,
    Decoder(charset_decoder::Class),
    Encoder(charset_encoder::Kind),
    CoderResult,
    FileVisitOption,
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        Buffer,
        ByteBuffer,
        HeapByteBuffer,
        HeapByteBufferR,
        MappedByteBuffer,
        MappedStorage,
        DirectByteBuffer,
        DirectByteBufferR,
        CharBuffer,
        HeapCharBuffer,
        HeapCharBufferR,
        StringCharBuffer,
        ShortBuffer,
        HeapShortBuffer,
        HeapShortBufferR,
        ByteBufferAsCharBufferB,
        ByteBufferAsCharBufferL,
        ByteBufferAsCharBufferRB,
        ByteBufferAsCharBufferRL,
        DirectCharBufferU,
        DirectCharBufferS,
        DirectCharBufferRU,
        DirectCharBufferRS,
        ByteBufferAsShortBufferB,
        ByteBufferAsShortBufferL,
        ByteBufferAsShortBufferRB,
        ByteBufferAsShortBufferRL,
        DirectShortBufferU,
        DirectShortBufferS,
        DirectShortBufferRU,
        DirectShortBufferRS,
        FloatBuffer,
        HeapFloatBuffer,
        HeapFloatBufferR,
        ByteBufferAsFloatBufferB,
        ByteBufferAsFloatBufferL,
        ByteBufferAsFloatBufferRB,
        ByteBufferAsFloatBufferRL,
        DirectFloatBufferU,
        DirectFloatBufferS,
        DirectFloatBufferRU,
        DirectFloatBufferRS,
        DoubleBuffer,
        HeapDoubleBuffer,
        HeapDoubleBufferR,
        ByteBufferAsDoubleBufferB,
        ByteBufferAsDoubleBufferL,
        ByteBufferAsDoubleBufferRB,
        ByteBufferAsDoubleBufferRL,
        DirectDoubleBufferU,
        DirectDoubleBufferS,
        DirectDoubleBufferRU,
        DirectDoubleBufferRS,
        IntBuffer,
        HeapIntBuffer,
        HeapIntBufferR,
        ByteBufferAsIntBufferB,
        ByteBufferAsIntBufferL,
        ByteBufferAsIntBufferRB,
        ByteBufferAsIntBufferRL,
        DirectIntBufferU,
        DirectIntBufferS,
        DirectIntBufferRU,
        DirectIntBufferRS,
        LongBuffer,
        HeapLongBuffer,
        HeapLongBufferR,
        ByteBufferAsLongBufferB,
        ByteBufferAsLongBufferL,
        ByteBufferAsLongBufferRB,
        ByteBufferAsLongBufferRL,
        DirectLongBufferU,
        DirectLongBufferS,
        DirectLongBufferRU,
        DirectLongBufferRS,
        Readable,
        ByteOrder,
        Decoder(charset_decoder::Class::Decoder),
        Decoder(charset_decoder::Class::Action),
        Decoder(charset_decoder::Class::Utf8),
        Decoder(charset_decoder::Class::Cesu8),
        Decoder(charset_decoder::Class::Iscii),
        Decoder(charset_decoder::Class::IsoJp),
        Decoder(charset_decoder::Class::IsoKr),
        Decoder(charset_decoder::Class::JisAuto),
        Decoder(charset_decoder::Class::IsoCn),
        Decoder(charset_decoder::Class::EucTw),
        Decoder(charset_decoder::Class::EucTwLegacy),
        Decoder(charset_decoder::Class::Ibm964),
        Decoder(charset_decoder::Class::Utf16),
        Decoder(charset_decoder::Class::Utf16Be),
        Decoder(charset_decoder::Class::Utf16Le),
        Decoder(charset_decoder::Class::Utf16LeBom),
        Decoder(charset_decoder::Class::Utf32),
        Decoder(charset_decoder::Class::Ascii),
        Decoder(charset_decoder::Class::Latin1),
        Decoder(charset_decoder::Class::SingleByte),
        Decoder(charset_decoder::Class::Jis),
        Decoder(charset_decoder::Class::JisLegacy),
        Decoder(charset_decoder::Class::Host),
        Decoder(charset_decoder::Class::HostLegacy),
        Decoder(charset_decoder::Class::EucSimple),
        Decoder(charset_decoder::Class::EucSimpleLegacy),
        Decoder(charset_decoder::Class::Gb18030),
        Decoder(charset_decoder::Class::Gb18030Legacy),
        Decoder(charset_decoder::Class::Ibm33722),
        Decoder(charset_decoder::Class::Ibm29626C),
        Decoder(charset_decoder::Class::EucOpen),
        Decoder(charset_decoder::Class::EucJp),
        Decoder(charset_decoder::Class::EucLinux),
        Decoder(charset_decoder::Class::DoubleByte),
        Encoder(charset_encoder::Kind::Base),
        Encoder(charset_encoder::Kind::Utf8),
        Encoder(charset_encoder::Kind::Cesu8),
        Encoder(charset_encoder::Kind::Iscii),
        Encoder(charset_encoder::Kind::IsoJp),
        Encoder(charset_encoder::Kind::IsoKr),
        Encoder(charset_encoder::Kind::IsoCnGb),
        Encoder(charset_encoder::Kind::IsoCnCns),
        Encoder(charset_encoder::Kind::EucTw),
        Encoder(charset_encoder::Kind::EucTwLegacy),
        Encoder(charset_encoder::Kind::Ibm964),
        Encoder(charset_encoder::Kind::Utf16),
        Encoder(charset_encoder::Kind::Utf16Be),
        Encoder(charset_encoder::Kind::Utf16Le),
        Encoder(charset_encoder::Kind::Utf16LeBom),
        Encoder(charset_encoder::Kind::Utf32),
        Encoder(charset_encoder::Kind::Ascii),
        Encoder(charset_encoder::Kind::Latin1),
        Encoder(charset_encoder::Kind::SingleByte),
        Encoder(charset_encoder::Kind::Jis),
        Encoder(charset_encoder::Kind::JisLegacy),
        Encoder(charset_encoder::Kind::Host),
        Encoder(charset_encoder::Kind::HostLegacy),
        Encoder(charset_encoder::Kind::EucSimple),
        Encoder(charset_encoder::Kind::EucSimpleLegacy),
        Encoder(charset_encoder::Kind::Gb18030),
        Encoder(charset_encoder::Kind::Gb18030Legacy),
        Encoder(charset_encoder::Kind::Ibm33722),
        Encoder(charset_encoder::Kind::Ibm29626C),
        Encoder(charset_encoder::Kind::EucOpen),
        Encoder(charset_encoder::Kind::EucJp),
        Encoder(charset_encoder::Kind::EucLinux),
        Encoder(charset_encoder::Kind::DoubleByte),
        CoderResult,
        FileVisitOption,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Buffer => "java/nio/Buffer",
            ByteBuffer => "java/nio/ByteBuffer",
            HeapByteBuffer => "java/nio/HeapByteBuffer",
            HeapByteBufferR => "java/nio/HeapByteBufferR",
            MappedByteBuffer => "java/nio/MappedByteBuffer",
            MappedStorage => "javawc/internal/MappedBufferStorage",
            DirectByteBuffer => "java/nio/DirectByteBuffer",
            DirectByteBufferR => "java/nio/DirectByteBufferR",
            CharBuffer => "java/nio/CharBuffer",
            HeapCharBuffer => "java/nio/HeapCharBuffer",
            HeapCharBufferR => "java/nio/HeapCharBufferR",
            StringCharBuffer => "java/nio/StringCharBuffer",
            ShortBuffer => "java/nio/ShortBuffer",
            HeapShortBuffer => "java/nio/HeapShortBuffer",
            HeapShortBufferR => "java/nio/HeapShortBufferR",
            ByteBufferAsCharBufferB => "java/nio/ByteBufferAsCharBufferB",
            ByteBufferAsCharBufferL => "java/nio/ByteBufferAsCharBufferL",
            ByteBufferAsCharBufferRB => "java/nio/ByteBufferAsCharBufferRB",
            ByteBufferAsCharBufferRL => "java/nio/ByteBufferAsCharBufferRL",
            DirectCharBufferU => "java/nio/DirectCharBufferU",
            DirectCharBufferS => "java/nio/DirectCharBufferS",
            DirectCharBufferRU => "java/nio/DirectCharBufferRU",
            DirectCharBufferRS => "java/nio/DirectCharBufferRS",
            ByteBufferAsShortBufferB => "java/nio/ByteBufferAsShortBufferB",
            ByteBufferAsShortBufferL => "java/nio/ByteBufferAsShortBufferL",
            ByteBufferAsShortBufferRB => "java/nio/ByteBufferAsShortBufferRB",
            ByteBufferAsShortBufferRL => "java/nio/ByteBufferAsShortBufferRL",
            DirectShortBufferU => "java/nio/DirectShortBufferU",
            DirectShortBufferS => "java/nio/DirectShortBufferS",
            DirectShortBufferRU => "java/nio/DirectShortBufferRU",
            DirectShortBufferRS => "java/nio/DirectShortBufferRS",
            FloatBuffer => "java/nio/FloatBuffer",
            HeapFloatBuffer => "java/nio/HeapFloatBuffer",
            HeapFloatBufferR => "java/nio/HeapFloatBufferR",
            ByteBufferAsFloatBufferB => "java/nio/ByteBufferAsFloatBufferB",
            ByteBufferAsFloatBufferL => "java/nio/ByteBufferAsFloatBufferL",
            ByteBufferAsFloatBufferRB => "java/nio/ByteBufferAsFloatBufferRB",
            ByteBufferAsFloatBufferRL => "java/nio/ByteBufferAsFloatBufferRL",
            DirectFloatBufferU => "java/nio/DirectFloatBufferU",
            DirectFloatBufferS => "java/nio/DirectFloatBufferS",
            DirectFloatBufferRU => "java/nio/DirectFloatBufferRU",
            DirectFloatBufferRS => "java/nio/DirectFloatBufferRS",
            DoubleBuffer => "java/nio/DoubleBuffer",
            HeapDoubleBuffer => "java/nio/HeapDoubleBuffer",
            HeapDoubleBufferR => "java/nio/HeapDoubleBufferR",
            ByteBufferAsDoubleBufferB => "java/nio/ByteBufferAsDoubleBufferB",
            ByteBufferAsDoubleBufferL => "java/nio/ByteBufferAsDoubleBufferL",
            ByteBufferAsDoubleBufferRB => "java/nio/ByteBufferAsDoubleBufferRB",
            ByteBufferAsDoubleBufferRL => "java/nio/ByteBufferAsDoubleBufferRL",
            DirectDoubleBufferU => "java/nio/DirectDoubleBufferU",
            DirectDoubleBufferS => "java/nio/DirectDoubleBufferS",
            DirectDoubleBufferRU => "java/nio/DirectDoubleBufferRU",
            DirectDoubleBufferRS => "java/nio/DirectDoubleBufferRS",
            IntBuffer => "java/nio/IntBuffer",
            HeapIntBuffer => "java/nio/HeapIntBuffer",
            HeapIntBufferR => "java/nio/HeapIntBufferR",
            ByteBufferAsIntBufferB => "java/nio/ByteBufferAsIntBufferB",
            ByteBufferAsIntBufferL => "java/nio/ByteBufferAsIntBufferL",
            ByteBufferAsIntBufferRB => "java/nio/ByteBufferAsIntBufferRB",
            ByteBufferAsIntBufferRL => "java/nio/ByteBufferAsIntBufferRL",
            DirectIntBufferU => "java/nio/DirectIntBufferU",
            DirectIntBufferS => "java/nio/DirectIntBufferS",
            DirectIntBufferRU => "java/nio/DirectIntBufferRU",
            DirectIntBufferRS => "java/nio/DirectIntBufferRS",
            LongBuffer => "java/nio/LongBuffer",
            HeapLongBuffer => "java/nio/HeapLongBuffer",
            HeapLongBufferR => "java/nio/HeapLongBufferR",
            ByteBufferAsLongBufferB => "java/nio/ByteBufferAsLongBufferB",
            ByteBufferAsLongBufferL => "java/nio/ByteBufferAsLongBufferL",
            ByteBufferAsLongBufferRB => "java/nio/ByteBufferAsLongBufferRB",
            ByteBufferAsLongBufferRL => "java/nio/ByteBufferAsLongBufferRL",
            DirectLongBufferU => "java/nio/DirectLongBufferU",
            DirectLongBufferS => "java/nio/DirectLongBufferS",
            DirectLongBufferRU => "java/nio/DirectLongBufferRU",
            DirectLongBufferRS => "java/nio/DirectLongBufferRS",
            Readable => "java/lang/Readable",
            ByteOrder => "java/nio/ByteOrder",
            Decoder(class) => class.name(),
            Encoder(class) => class.name(),
            CoderResult => "java/nio/charset/CoderResult",
            FileVisitOption => "java/nio/file/FileVisitOption",
        }
    }

    pub fn parent(self) -> Builtin {
        Builtin::Nio(match self {
            Buffer | ByteOrder | Readable | MappedStorage | CoderResult => return Builtin::Object,
            Decoder(class) => return class.parent(),
            Encoder(class) => return class.parent(),
            FileVisitOption => return Builtin::Enum,
            ByteBuffer | CharBuffer | ShortBuffer | IntBuffer | LongBuffer | FloatBuffer
            | DoubleBuffer => Buffer,
            HeapByteBuffer | MappedByteBuffer => ByteBuffer,
            HeapByteBufferR => HeapByteBuffer,
            DirectByteBuffer => MappedByteBuffer,
            DirectByteBufferR => DirectByteBuffer,
            HeapCharBuffer | StringCharBuffer => CharBuffer,
            HeapCharBufferR => HeapCharBuffer,
            ByteBufferAsCharBufferB
            | ByteBufferAsCharBufferL
            | DirectCharBufferU
            | DirectCharBufferS => CharBuffer,
            ByteBufferAsCharBufferRB => ByteBufferAsCharBufferB,
            ByteBufferAsCharBufferRL => ByteBufferAsCharBufferL,
            DirectCharBufferRU => DirectCharBufferU,
            DirectCharBufferRS => DirectCharBufferS,
            HeapShortBuffer
            | ByteBufferAsShortBufferB
            | ByteBufferAsShortBufferL
            | DirectShortBufferU
            | DirectShortBufferS => ShortBuffer,
            HeapShortBufferR => HeapShortBuffer,
            ByteBufferAsShortBufferRB => ByteBufferAsShortBufferB,
            ByteBufferAsShortBufferRL => ByteBufferAsShortBufferL,
            DirectShortBufferRU => DirectShortBufferU,
            DirectShortBufferRS => DirectShortBufferS,
            HeapFloatBuffer
            | ByteBufferAsFloatBufferB
            | ByteBufferAsFloatBufferL
            | DirectFloatBufferU
            | DirectFloatBufferS => FloatBuffer,
            HeapFloatBufferR => HeapFloatBuffer,
            ByteBufferAsFloatBufferRB => ByteBufferAsFloatBufferB,
            ByteBufferAsFloatBufferRL => ByteBufferAsFloatBufferL,
            DirectFloatBufferRU => DirectFloatBufferU,
            DirectFloatBufferRS => DirectFloatBufferS,
            HeapDoubleBuffer
            | ByteBufferAsDoubleBufferB
            | ByteBufferAsDoubleBufferL
            | DirectDoubleBufferU
            | DirectDoubleBufferS => DoubleBuffer,
            HeapDoubleBufferR => HeapDoubleBuffer,
            ByteBufferAsDoubleBufferRB => ByteBufferAsDoubleBufferB,
            ByteBufferAsDoubleBufferRL => ByteBufferAsDoubleBufferL,
            DirectDoubleBufferRU => DirectDoubleBufferU,
            DirectDoubleBufferRS => DirectDoubleBufferS,
            HeapIntBuffer
            | ByteBufferAsIntBufferB
            | ByteBufferAsIntBufferL
            | DirectIntBufferU
            | DirectIntBufferS => IntBuffer,
            HeapIntBufferR => HeapIntBuffer,
            ByteBufferAsIntBufferRB => ByteBufferAsIntBufferB,
            ByteBufferAsIntBufferRL => ByteBufferAsIntBufferL,
            DirectIntBufferRU => DirectIntBufferU,
            DirectIntBufferRS => DirectIntBufferS,
            HeapLongBuffer
            | ByteBufferAsLongBufferB
            | ByteBufferAsLongBufferL
            | DirectLongBufferU
            | DirectLongBufferS => LongBuffer,
            HeapLongBufferR => HeapLongBuffer,
            ByteBufferAsLongBufferRB => ByteBufferAsLongBufferB,
            ByteBufferAsLongBufferRL => ByteBufferAsLongBufferL,
            DirectLongBufferRU => DirectLongBufferU,
            DirectLongBufferRS => DirectLongBufferS,
        })
    }

    pub fn access(self) -> u16 {
        match self {
            Buffer | ByteBuffer | MappedByteBuffer | CharBuffer | ShortBuffer | IntBuffer
            | LongBuffer | FloatBuffer | DoubleBuffer => PUBLIC | ABSTRACT,
            ByteBufferAsCharBufferRB
            | ByteBufferAsCharBufferRL
            | DirectCharBufferRU
            | DirectCharBufferRS => FINAL,
            HeapShortBufferR
            | ByteBufferAsShortBufferRB
            | ByteBufferAsShortBufferRL
            | DirectShortBufferRU
            | DirectShortBufferRS => FINAL,
            HeapFloatBufferR
            | ByteBufferAsFloatBufferRB
            | ByteBufferAsFloatBufferRL
            | DirectFloatBufferRU
            | DirectFloatBufferRS => FINAL,
            HeapDoubleBufferR
            | ByteBufferAsDoubleBufferRB
            | ByteBufferAsDoubleBufferRL
            | DirectDoubleBufferRU
            | DirectDoubleBufferRS => FINAL,
            HeapIntBufferR
            | ByteBufferAsIntBufferRB
            | ByteBufferAsIntBufferRL
            | DirectIntBufferRU
            | DirectIntBufferRS => FINAL,
            HeapLongBufferR
            | ByteBufferAsLongBufferRB
            | ByteBufferAsLongBufferRL
            | DirectLongBufferRU
            | DirectLongBufferRS => FINAL,
            Readable => PUBLIC | ABSTRACT | INTERFACE,
            ByteOrder => PUBLIC | FINAL,
            MappedStorage => FINAL,
            Decoder(class) => class.access(),
            Encoder(class) => class.access(),
            CoderResult => PUBLIC | FINAL,
            FileVisitOption => PUBLIC | FINAL | ENUM,
            _ => 0,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Buffer => &[ValType::I32; 4],
            ByteBuffer | CharBuffer | ShortBuffer | IntBuffer | LongBuffer | FloatBuffer
            | DoubleBuffer => &[PAYLOAD, ValType::I32, ValType::I32],
            ByteOrder => &[PAYLOAD, ValType::I32],
            DirectByteBuffer => &[PAYLOAD, ValType::I64],
            MappedStorage => mapping::STORAGE_FIELDS,
            Decoder(class) => class.fields(),
            Encoder(class) => class.fields(),
            CoderResult => coder_result::FIELDS,
            _ => &[],
        }
    }
}

const BUFFER: &str = "()Ljava/nio/Buffer;";
const BUFFER_INT: &str = "(I)Ljava/nio/Buffer;";
const BUFFER_RANGE: &str = "(II)Ljava/nio/Buffer;";
const BYTE_BUFFER: &str = "()Ljava/nio/ByteBuffer;";
const BYTE_BUFFER_INT: &str = "(I)Ljava/nio/ByteBuffer;";
const BYTE_BUFFER_RANGE: &str = "(II)Ljava/nio/ByteBuffer;";
const CHAR_BUFFER: &str = "()Ljava/nio/CharBuffer;";
const CHAR_BUFFER_INT: &str = "(I)Ljava/nio/CharBuffer;";
const CHAR_BUFFER_RANGE: &str = "(II)Ljava/nio/CharBuffer;";
const SHORT_BUFFER: &str = "()Ljava/nio/ShortBuffer;";
const SHORT_BUFFER_INT: &str = "(I)Ljava/nio/ShortBuffer;";
const FLOAT_BUFFER: &str = "()Ljava/nio/FloatBuffer;";
const FLOAT_BUFFER_INT: &str = "(I)Ljava/nio/FloatBuffer;";
const DOUBLE_BUFFER: &str = "()Ljava/nio/DoubleBuffer;";
const DOUBLE_BUFFER_INT: &str = "(I)Ljava/nio/DoubleBuffer;";
const INT_BUFFER: &str = "()Ljava/nio/IntBuffer;";
const INT_BUFFER_INT: &str = "(I)Ljava/nio/IntBuffer;";
const LONG_BUFFER: &str = "()Ljava/nio/LongBuffer;";
const LONG_BUFFER_INT: &str = "(I)Ljava/nio/LongBuffer;";
const BYTE_ORDER: &str = "()Ljava/nio/ByteOrder;";

#[derive(Clone, Copy)]
pub(super) enum State {
    Position,
    Limit,
    Mark,
    Reset,
    Clear,
    Flip,
    Rewind,
}

#[derive(Clone, Copy)]
pub(super) enum View {
    Slice,
    IndexedSlice,
    Duplicate,
    ReadOnly,
    SubSequence,
}

#[derive(Clone, Copy)]
pub(super) enum Order {
    Get,
    Set,
    Native,
    Name,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract(u16),
    AlignmentOffset,
    AlignedSlice,
    AsCharBuffer,
    Allocate(bool),
    Wrap(bool),
    Field(u32),
    Remaining(bool),
    State(State, u16),
    Flags(i32, bool),
    Array(bool),
    View(View, u16),
    Access(access::Operation, u16),
    Primitive(primitive::Operation),
    Mapped(mapping::Method),
    Character(char_buffer::Method),
    CustomCoder(custom_coder::Method),
    CharsetDecoder(charset_decoder::Method),
    CharsetEncoder(charset_encoder::Method),
    CoderResult(coder_result::Method),
    Integral(integral_buffer::Method),
    ByteValue(ByteValue),
    Order(Order),
    FileVisitOptionValues,
    FileVisitOptionByName,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Buffer, "capacity", "()I") => Self::Field(CAPACITY),
        (Buffer, "position", "()I") => Self::Field(POSITION),
        (Buffer, "limit", "()I") => Self::Field(LIMIT),
        (Buffer, "remaining", "()I") => Self::Remaining(false),
        (Buffer, "hasRemaining", "()Z") => Self::Remaining(true),
        (Buffer, "isDirect" | "isReadOnly" | "hasArray", "()Z") => Self::Abstract(8),
        (Buffer, "array", "()Ljava/lang/Object;") => Self::Abstract(8),
        (Buffer, "arrayOffset", "()I") => Self::Abstract(8),
        (Buffer, "slice" | "duplicate", BUFFER) => Self::Abstract(9),
        (Buffer, "slice", BUFFER_RANGE) => Self::Abstract(13),
        (Buffer, "position", BUFFER_INT) => Self::State(State::Position, 8),
        (Buffer, "limit", BUFFER_INT) => Self::State(State::Limit, 8),
        (Buffer, "mark", BUFFER) => Self::State(State::Mark, 8),
        (Buffer, "reset", BUFFER) => Self::State(State::Reset, 8),
        (Buffer, "clear", BUFFER) => Self::State(State::Clear, 8),
        (Buffer, "flip", BUFFER) => Self::State(State::Flip, 8),
        (Buffer, "rewind", BUFFER) => Self::State(State::Rewind, 8),
        (ByteBuffer, "position", BUFFER_INT | BYTE_BUFFER_INT) => Self::State(State::Position, 9),
        (ByteBuffer, "limit", BUFFER_INT | BYTE_BUFFER_INT) => Self::State(State::Limit, 9),
        (ByteBuffer, "mark", BUFFER | BYTE_BUFFER) => Self::State(State::Mark, 9),
        (ByteBuffer, "reset", BUFFER | BYTE_BUFFER) => Self::State(State::Reset, 9),
        (ByteBuffer, "clear", BUFFER | BYTE_BUFFER) => Self::State(State::Clear, 9),
        (ByteBuffer, "flip", BUFFER | BYTE_BUFFER) => Self::State(State::Flip, 9),
        (ByteBuffer, "rewind", BUFFER | BYTE_BUFFER) => Self::State(State::Rewind, 9),
        (ByteBuffer, "allocate" | "allocateDirect", BYTE_BUFFER_INT) => Self::Allocate(name == "allocateDirect"),
        (ByteBuffer, "wrap", "([B)Ljava/nio/ByteBuffer;" | "([BII)Ljava/nio/ByteBuffer;") => Self::Wrap(descriptor.starts_with("([BII")),
        (ByteBuffer, "alignmentOffset", "(II)I") => Self::AlignmentOffset,
        (ByteBuffer, "alignedSlice", BYTE_BUFFER_INT) => Self::AlignedSlice,
        (ByteBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (ByteBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (ByteBuffer, "hasArray", "()Z") => Self::Flags(DIRECT | READ_ONLY, true),
        (ByteBuffer, "array", "()[B" | "()Ljava/lang/Object;") => Self::Array(false),
        (ByteBuffer, "arrayOffset", "()I") => Self::Array(true),
        (ByteBuffer, "slice", BUFFER | BYTE_BUFFER) => Self::View(View::Slice, if descriptor == BUFFER { 9 } else { 8 }),
        (ByteBuffer, "slice", BUFFER_RANGE | BYTE_BUFFER_RANGE) => Self::View(View::IndexedSlice, 13),
        (ByteBuffer, "duplicate", BUFFER | BYTE_BUFFER) => Self::View(View::Duplicate, if descriptor == BUFFER { 9 } else { 8 }),
        (ByteBuffer, "asReadOnlyBuffer", BYTE_BUFFER) => Self::View(View::ReadOnly, 8),
        (ByteBuffer, "equals", "(Ljava/lang/Object;)Z") => Self::ByteValue(ByteValue::Equals),
        (ByteBuffer, "hashCode", "()I") => Self::ByteValue(ByteValue::Hash),
        (ByteBuffer, "compareTo", "(Ljava/nio/ByteBuffer;)I" | "(Ljava/lang/Object;)I") =>
            Self::ByteValue(ByteValue::Compare { bridge: descriptor == "(Ljava/lang/Object;)I" }),
        (ByteBuffer, "mismatch", "(Ljava/nio/ByteBuffer;)I") => Self::ByteValue(ByteValue::Mismatch),
        (ByteBuffer, "toString", "()Ljava/lang/String;") => Self::ByteValue(ByteValue::Text),
        (ByteBuffer, "asCharBuffer", CHAR_BUFFER) => Self::AsCharBuffer,
        (ByteBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (ByteBuffer, "order", "(Ljava/nio/ByteOrder;)Ljava/nio/ByteBuffer;") => Self::Order(Order::Set),
        (MappedByteBuffer, "position", "(I)Ljava/nio/MappedByteBuffer;") => Self::State(State::Position, 9),
        (MappedByteBuffer, "limit", "(I)Ljava/nio/MappedByteBuffer;") => Self::State(State::Limit, 9),
        (MappedByteBuffer, "mark", "()Ljava/nio/MappedByteBuffer;") => Self::State(State::Mark, 9),
        (MappedByteBuffer, "reset", "()Ljava/nio/MappedByteBuffer;") => Self::State(State::Reset, 9),
        (MappedByteBuffer, "clear", "()Ljava/nio/MappedByteBuffer;") => Self::State(State::Clear, 9),
        (MappedByteBuffer, "flip", "()Ljava/nio/MappedByteBuffer;") => Self::State(State::Flip, 9),
        (MappedByteBuffer, "rewind", "()Ljava/nio/MappedByteBuffer;") => Self::State(State::Rewind, 9),
        (MappedByteBuffer, "slice", "()Ljava/nio/MappedByteBuffer;") => Self::View(View::Slice, 17),
        (MappedByteBuffer, "slice", "(II)Ljava/nio/MappedByteBuffer;") => Self::View(View::IndexedSlice, 17),
        (MappedByteBuffer, "duplicate", "()Ljava/nio/MappedByteBuffer;") => Self::View(View::Duplicate, 17),
        (MappedByteBuffer, "compact", "()Ljava/nio/MappedByteBuffer;") => Self::Access(access::Operation::Compact, 17),
        (ByteOrder, "nativeOrder", BYTE_ORDER) => Self::Order(Order::Native),
        (ByteOrder, "toString", "()Ljava/lang/String;") => Self::Order(Order::Name),
        (CharBuffer, "position", BUFFER_INT | CHAR_BUFFER_INT) => Self::State(State::Position, 9),
        (CharBuffer, "limit", BUFFER_INT | CHAR_BUFFER_INT) => Self::State(State::Limit, 9),
        (CharBuffer, "mark", BUFFER | CHAR_BUFFER) => Self::State(State::Mark, 9),
        (CharBuffer, "reset", BUFFER | CHAR_BUFFER) => Self::State(State::Reset, 9),
        (CharBuffer, "clear", BUFFER | CHAR_BUFFER) => Self::State(State::Clear, 9),
        (CharBuffer, "flip", BUFFER | CHAR_BUFFER) => Self::State(State::Flip, 9),
        (CharBuffer, "rewind", BUFFER | CHAR_BUFFER) => Self::State(State::Rewind, 9),
        (CharBuffer, "allocate", CHAR_BUFFER_INT) => Self::Allocate(false),
        (CharBuffer, "wrap", "([C)Ljava/nio/CharBuffer;" | "([CII)Ljava/nio/CharBuffer;") => Self::Wrap(descriptor.starts_with("([CII")),
        (CharBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (CharBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (CharBuffer, "hasArray", "()Z") => Self::Flags(DIRECT | READ_ONLY | SEQUENCE | integral_buffer::BYTE_BACKED, true),
        (CharBuffer, "array", "()[C" | "()Ljava/lang/Object;") => Self::Array(false),
        (CharBuffer, "arrayOffset", "()I") => Self::Array(true),
        (CharBuffer, "slice", BUFFER | CHAR_BUFFER) => Self::View(View::Slice, if descriptor == BUFFER { 9 } else { 8 }),
        (CharBuffer, "slice", BUFFER_RANGE | CHAR_BUFFER_RANGE) => Self::View(View::IndexedSlice, 13),
        (CharBuffer, "duplicate", BUFFER | CHAR_BUFFER) => Self::View(View::Duplicate, if descriptor == BUFFER { 9 } else { 8 }),
        (CharBuffer, "asReadOnlyBuffer", CHAR_BUFFER) => Self::View(View::ReadOnly, 8),
        (CharBuffer, "subSequence", "(II)Ljava/lang/CharSequence;" | CHAR_BUFFER_RANGE) => Self::View(View::SubSequence, 8),
        (ShortBuffer, "position", BUFFER_INT | SHORT_BUFFER_INT) => Self::State(State::Position, 9),
        (ShortBuffer, "limit", BUFFER_INT | SHORT_BUFFER_INT) => Self::State(State::Limit, 9),
        (ShortBuffer, "mark", BUFFER | SHORT_BUFFER) => Self::State(State::Mark, 9),
        (ShortBuffer, "reset", BUFFER | SHORT_BUFFER) => Self::State(State::Reset, 9),
        (ShortBuffer, "clear", BUFFER | SHORT_BUFFER) => Self::State(State::Clear, 9),
        (ShortBuffer, "flip", BUFFER | SHORT_BUFFER) => Self::State(State::Flip, 9),
        (ShortBuffer, "rewind", BUFFER | SHORT_BUFFER) => Self::State(State::Rewind, 9),
        (ShortBuffer, "allocate", SHORT_BUFFER_INT) => Self::Allocate(false),
        (ShortBuffer, "wrap", "([S)Ljava/nio/ShortBuffer;" | "([SII)Ljava/nio/ShortBuffer;") => Self::Wrap(descriptor.starts_with("([SII")),
        (ShortBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (ShortBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (ShortBuffer, "hasArray", "()Z") => Self::Flags(integral_buffer::BYTE_BACKED | READ_ONLY, true),
        (ShortBuffer, "array", "()[S" | "()Ljava/lang/Object;") => Self::Array(false),
        (ShortBuffer, "arrayOffset", "()I") => Self::Array(true),
        (ShortBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (FloatBuffer, "position", BUFFER_INT | FLOAT_BUFFER_INT) => Self::State(State::Position, 9),
        (FloatBuffer, "limit", BUFFER_INT | FLOAT_BUFFER_INT) => Self::State(State::Limit, 9),
        (FloatBuffer, "mark", BUFFER | FLOAT_BUFFER) => Self::State(State::Mark, 9),
        (FloatBuffer, "reset", BUFFER | FLOAT_BUFFER) => Self::State(State::Reset, 9),
        (FloatBuffer, "clear", BUFFER | FLOAT_BUFFER) => Self::State(State::Clear, 9),
        (FloatBuffer, "flip", BUFFER | FLOAT_BUFFER) => Self::State(State::Flip, 9),
        (FloatBuffer, "rewind", BUFFER | FLOAT_BUFFER) => Self::State(State::Rewind, 9),
        (FloatBuffer, "allocate", FLOAT_BUFFER_INT) => Self::Allocate(false),
        (FloatBuffer, "wrap", "([F)Ljava/nio/FloatBuffer;" | "([FII)Ljava/nio/FloatBuffer;") => Self::Wrap(descriptor.starts_with("([FII")),
        (FloatBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (FloatBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (FloatBuffer, "hasArray", "()Z") => Self::Flags(integral_buffer::BYTE_BACKED | READ_ONLY, true),
        (FloatBuffer, "array", "()[F" | "()Ljava/lang/Object;") => Self::Array(false),
        (FloatBuffer, "arrayOffset", "()I") => Self::Array(true),
        (FloatBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (DoubleBuffer, "position", BUFFER_INT | DOUBLE_BUFFER_INT) => Self::State(State::Position, 9),
        (DoubleBuffer, "limit", BUFFER_INT | DOUBLE_BUFFER_INT) => Self::State(State::Limit, 9),
        (DoubleBuffer, "mark", BUFFER | DOUBLE_BUFFER) => Self::State(State::Mark, 9),
        (DoubleBuffer, "reset", BUFFER | DOUBLE_BUFFER) => Self::State(State::Reset, 9),
        (DoubleBuffer, "clear", BUFFER | DOUBLE_BUFFER) => Self::State(State::Clear, 9),
        (DoubleBuffer, "flip", BUFFER | DOUBLE_BUFFER) => Self::State(State::Flip, 9),
        (DoubleBuffer, "rewind", BUFFER | DOUBLE_BUFFER) => Self::State(State::Rewind, 9),
        (DoubleBuffer, "allocate", DOUBLE_BUFFER_INT) => Self::Allocate(false),
        (DoubleBuffer, "wrap", "([D)Ljava/nio/DoubleBuffer;" | "([DII)Ljava/nio/DoubleBuffer;") => Self::Wrap(descriptor.starts_with("([DII")),
        (DoubleBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (DoubleBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (DoubleBuffer, "hasArray", "()Z") => Self::Flags(integral_buffer::BYTE_BACKED | READ_ONLY, true),
        (DoubleBuffer, "array", "()[D" | "()Ljava/lang/Object;") => Self::Array(false),
        (DoubleBuffer, "arrayOffset", "()I") => Self::Array(true),
        (DoubleBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (IntBuffer, "position", BUFFER_INT | INT_BUFFER_INT) => Self::State(State::Position, 9),
        (IntBuffer, "limit", BUFFER_INT | INT_BUFFER_INT) => Self::State(State::Limit, 9),
        (IntBuffer, "mark", BUFFER | INT_BUFFER) => Self::State(State::Mark, 9),
        (IntBuffer, "reset", BUFFER | INT_BUFFER) => Self::State(State::Reset, 9),
        (IntBuffer, "clear", BUFFER | INT_BUFFER) => Self::State(State::Clear, 9),
        (IntBuffer, "flip", BUFFER | INT_BUFFER) => Self::State(State::Flip, 9),
        (IntBuffer, "rewind", BUFFER | INT_BUFFER) => Self::State(State::Rewind, 9),
        (IntBuffer, "allocate", INT_BUFFER_INT) => Self::Allocate(false),
        (IntBuffer, "wrap", "([I)Ljava/nio/IntBuffer;" | "([III)Ljava/nio/IntBuffer;") => Self::Wrap(descriptor.starts_with("([III")),
        (IntBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (IntBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (IntBuffer, "hasArray", "()Z") => Self::Flags(integral_buffer::BYTE_BACKED | READ_ONLY, true),
        (IntBuffer, "array", "()[I" | "()Ljava/lang/Object;") => Self::Array(false),
        (IntBuffer, "arrayOffset", "()I") => Self::Array(true),
        (IntBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (LongBuffer, "position", BUFFER_INT | LONG_BUFFER_INT) => Self::State(State::Position, 9),
        (LongBuffer, "limit", BUFFER_INT | LONG_BUFFER_INT) => Self::State(State::Limit, 9),
        (LongBuffer, "mark", BUFFER | LONG_BUFFER) => Self::State(State::Mark, 9),
        (LongBuffer, "reset", BUFFER | LONG_BUFFER) => Self::State(State::Reset, 9),
        (LongBuffer, "clear", BUFFER | LONG_BUFFER) => Self::State(State::Clear, 9),
        (LongBuffer, "flip", BUFFER | LONG_BUFFER) => Self::State(State::Flip, 9),
        (LongBuffer, "rewind", BUFFER | LONG_BUFFER) => Self::State(State::Rewind, 9),
        (LongBuffer, "allocate", LONG_BUFFER_INT) => Self::Allocate(false),
        (LongBuffer, "wrap", "([J)Ljava/nio/LongBuffer;" | "([JII)Ljava/nio/LongBuffer;") => Self::Wrap(descriptor.starts_with("([JII")),
        (LongBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (LongBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (LongBuffer, "hasArray", "()Z") => Self::Flags(integral_buffer::BYTE_BACKED | READ_ONLY, true),
        (LongBuffer, "array", "()[J" | "()Ljava/lang/Object;") => Self::Array(false),
        (LongBuffer, "arrayOffset", "()I") => Self::Array(true),
        (LongBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (CharBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (CharBuffer, "length", "()I") => Self::Remaining(false),
        (Readable, "read", "(Ljava/nio/CharBuffer;)I") => Self::Abstract(8),
        (FileVisitOption, "values", "()[Ljava/nio/file/FileVisitOption;") => Self::FileVisitOptionValues,
        (FileVisitOption, "valueOf", "(Ljava/lang/String;)Ljava/nio/file/FileVisitOption;") => Self::FileVisitOptionByName,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if let Some(method) = custom_coder::Method::operation(class, name, descriptor) {
            return Some(Self::CustomCoder(method));
        }
        if let Decoder(class) = class {
            return charset_decoder::Method::operation(class, name, descriptor)
                .map(Self::CharsetDecoder);
        }
        if matches!(class, Encoder(_)) {
            return charset_encoder::Method::operation(class, name, descriptor)
                .map(Self::CharsetEncoder);
        }
        if class == CoderResult {
            return coder_result::Method::operation(class, name, descriptor).map(Self::CoderResult);
        }
        if let Some((operation, release)) = access::Operation::operation(class, name, descriptor) {
            return Some(Self::Access(operation, release));
        }
        if class == ByteBuffer {
            if let Some(operation) = primitive::Operation::find(name, descriptor) {
                return Some(Self::Primitive(operation));
            }
        }
        Self::operation(class, name, descriptor)
            .or_else(|| mapping::Method::operation(class, name, descriptor).map(Self::Mapped))
            .or_else(|| {
                char_buffer::Method::operation(class, name, descriptor).map(Self::Character)
            })
            .or_else(|| integral_buffer::Method::find(class, name, descriptor).map(Self::Integral))
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let decoder = match class {
            Decoder(class) => Some(class),
            _ => None,
        };
        Self::operation_signatures(class)
            .chain(mapping::Method::operation_signatures(class))
            .chain(access::Operation::signatures(class))
            .chain(primitive::Operation::signatures(class))
            .chain(char_buffer::Method::operation_signatures(class))
            .chain(integral_buffer::Method::signatures(class))
            .chain(custom_coder::Method::operation_signatures(class))
            .chain(charset_encoder::Method::operation_signatures(class))
            .chain(coder_result::Method::operation_signatures(class))
            .chain(
                decoder
                    .into_iter()
                    .flat_map(charset_decoder::Method::operation_signatures),
            )
    }

    pub fn since(self) -> u16 {
        match self {
            Self::AlignmentOffset | Self::AlignedSlice => 9,
            Self::Abstract(release)
            | Self::State(_, release)
            | Self::View(_, release)
            | Self::Access(_, release) => release,
            Self::Character(method) => method.since(),
            Self::Integral(method) => method.since(),
            Self::ByteValue(method) => method.since(),
            Self::Mapped(method) => method.since(),
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract(_) => ABSTRACT,
                Self::AlignmentOffset | Self::AlignedSlice | Self::Mapped(_) => FINAL,
                Self::ByteValue(ByteValue::Compare { bridge: true }) => {
                    crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
                }
                Self::Allocate(_)
                | Self::Wrap(_)
                | Self::Order(Order::Native)
                | Self::FileVisitOptionValues
                | Self::FileVisitOptionByName => STATIC,
                Self::Character(method) => method.access(),
                Self::Integral(method) if method.bridge() => {
                    crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
                }
                Self::CustomCoder(method) => return method.access(),
                Self::CharsetDecoder(method) => method.access(),
                Self::CharsetEncoder(method) => method.access(),
                Self::CoderResult(method) => method.access(),
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::for_storage(class, linker)?;
        let locals = match self {
            Self::Abstract(_) => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::AsCharBuffer => integral_buffer::from_byte_buffer(
                integral_buffer::Kind::Char,
                layout,
                linker,
                &mut code,
            ),
            Self::Allocate(direct) => layout.allocate(direct, linker, &mut code),
            Self::Wrap(range) => layout.wrap(range, linker, &mut code),
            Self::Field(field) => {
                layout.get(0, field, &mut code);
                Vec::new()
            }
            Self::Remaining(boolean) => {
                layout.remaining(0, &mut code);
                if boolean {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
                Vec::new()
            }
            Self::State(state, _) => {
                layout.state(state, linker, &mut code);
                Vec::new()
            }
            Self::Flags(mask, inverse) => {
                layout.flag(0, mask, &mut code);
                if inverse {
                    code.push(W::I32Eqz);
                } else {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
                Vec::new()
            }
            Self::Array(offset) => {
                layout.flag(
                    0,
                    DIRECT | SEQUENCE | integral_buffer::BYTE_BACKED,
                    &mut code,
                );
                reject(Builtin::UnsupportedOperationException, linker, &mut code);
                layout.require_writable(0, linker, &mut code);
                layout.get(0, if offset { OFFSET } else { CONTENT }, &mut code);
                Vec::new()
            }
            Self::AlignmentOffset => alignment::offset(layout, linker, &mut code)?,
            Self::AlignedSlice => alignment::slice(layout, linker, &mut code)?,
            Self::View(view, _) => layout.view(view, linker, &mut code),
            Self::Access(operation, _) => operation.emit(layout, linker, &mut code)?,
            Self::Primitive(operation) => operation.emit(layout, linker, &mut code),
            Self::Mapped(operation) => operation.emit(layout, linker, &mut code),
            Self::Character(method) => method.emit(layout, linker, &mut code)?,
            Self::CustomCoder(method) => method.emit(class, linker, &mut code)?,
            Self::CharsetDecoder(method) => {
                let class = linker.classes.load_builtin(Builtin::Nio(class));
                method.emit(class, layout, linker, &mut code)?
            }
            Self::CharsetEncoder(method) => {
                let class = linker.classes.load_builtin(Builtin::Nio(class));
                method.emit(class, linker, &mut code)?
            }
            Self::CoderResult(method) => {
                let class = linker.classes.load_builtin(Builtin::Nio(class));
                method.emit(class, linker, &mut code)?
            }
            Self::Integral(method) => method.emit(layout, linker, &mut code)?,
            Self::ByteValue(method) => method.emit(layout, linker, &mut code)?,
            Self::Order(order) => {
                layout.order(order, linker, &mut code);
                Vec::new()
            }
            Self::FileVisitOptionValues => {
                super::enums::values(Builtin::Nio(FileVisitOption), linker, &mut code)?;
                Vec::new()
            }
            Self::FileVisitOptionByName => {
                super::enums::value_of(Builtin::Nio(FileVisitOption), linker, &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// Initialize an ordinary direct buffer on its first conversion or view.
// Slices and duplicates inherit the identity of the original allocation,
// with their individual byte offsets kept in OFFSET.
pub(super) fn direct_identity<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    if linker.classes.target_release() < 22 {
        code.extend([W::RefNull(super::link::NULL_REF), W::I64Const(0)]);
        return;
    }
    let direct = linker.classes.load_builtin(Builtin::Nio(DirectByteBuffer));
    super::documents::field(direct, DIRECT_SCOPE, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(direct),
    ]);
    super::foreign::direct_base(linker, code);
    code.extend([
        W::StructSet {
            struct_type_index: direct,
            field_index: DIRECT_BASE,
        },
        W::LocalGet(0),
        cast(direct),
    ]);
    super::foreign::direct_scope(linker, code);
    code.extend([
        W::StructSet {
            struct_type_index: direct,
            field_index: DIRECT_SCOPE,
        },
        W::End,
    ]);
    super::documents::field(direct, DIRECT_SCOPE, 0, code);
    super::documents::field(direct, DIRECT_BASE, 0, code);
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    buffer: u32,
    storage: u32,
    pub(super) array: u32,
    mapped_type: u32,
    unsupported_mapped: u32,
    direct_check: Option<(u32, u32)>,
    character: bool,
    integral: Option<integral_buffer::Kind>,
}

impl Layout {
    pub(super) fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Self::for_storage(ByteBuffer, linker)
    }

    pub(super) fn for_storage<R: Read + Seek>(
        class: Class,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let (storage, array) = match class {
            CharBuffer => (CharBuffer, "[C"),
            ShortBuffer => (ShortBuffer, "[S"),
            FloatBuffer => (FloatBuffer, "[F"),
            DoubleBuffer => (DoubleBuffer, "[D"),
            IntBuffer => (IntBuffer, "[I"),
            LongBuffer => (LongBuffer, "[J"),
            _ => (ByteBuffer, "[B"),
        };
        Ok(Self {
            buffer: linker.classes.load_builtin(Builtin::Nio(Buffer)),
            storage: linker.classes.load_builtin(Builtin::Nio(storage)),
            array: linker.classes.load(array)?,
            mapped_type: linker.classes.load_builtin(Builtin::Nio(MappedStorage)),
            unsupported_mapped: linker.exception(Builtin::UnsupportedOperationException),
            direct_check: if linker.classes.target_release() >= 22 {
                Some((
                    linker.classes.load_builtin(Builtin::Nio(DirectByteBuffer)),
                    super::foreign::scope_check_function(linker)?,
                ))
            } else {
                None
            },
            character: class == CharBuffer,
            integral: match class {
                ShortBuffer => Some(integral_buffer::Kind::Short),
                FloatBuffer => Some(integral_buffer::Kind::Float),
                DoubleBuffer => Some(integral_buffer::Kind::Double),
                IntBuffer => Some(integral_buffer::Kind::Int),
                LongBuffer => Some(integral_buffer::Kind::Long),
                _ => None,
            },
        })
    }

    fn heap_class(self) -> Class {
        if self.character {
            HeapCharBuffer
        } else if let Some(kind) = self.integral {
            kind.heap()
        } else {
            HeapByteBuffer
        }
    }

    fn heap_flags(self) -> i32 {
        if self.integral.is_some() {
            LITTLE_ENDIAN
        } else {
            0
        }
    }

    pub(super) fn get(self, object: u32, field: u32, code: &mut Vec<W<'static>>) {
        let class = self.field_class(field);
        code.extend([
            W::LocalGet(object),
            cast(class),
            W::StructGet {
                struct_type_index: class,
                field_index: field,
            },
        ]);
    }

    fn field_class(self, field: u32) -> u32 {
        if field <= CAPACITY {
            self.buffer
        } else {
            self.storage
        }
    }

    pub(super) fn set(
        self,
        object: u32,
        field: u32,
        code: &mut Vec<W<'static>>,
        value: impl FnOnce(&mut Vec<W<'static>>),
    ) {
        let class = self.field_class(field);
        code.extend([W::LocalGet(object), cast(class)]);
        value(code);
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: field,
        });
    }

    pub(super) fn contents(self, object: u32, code: &mut Vec<W<'static>>) {
        if !self.character {
            mapping::test(self, object, code);
            code.push(W::If(BlockType::Empty));
            code.extend(exceptions::throw_new(self.unsupported_mapped));
            code.push(W::End);
        }
        self.array_contents(object, code);
    }

    fn array_contents(self, object: u32, code: &mut Vec<W<'static>>) {
        self.backing(object, code);
        code.push(cast(self.array));
    }

    // Creating a view does not access any bytes. Defer lifetime and thread
    // checks until the actual load, store, or transfer.
    pub(super) fn view_backing(self, object: u32, code: &mut Vec<W<'static>>) {
        self.get(object, CONTENT, code);
    }

    // A typed direct view keeps its owning ByteBuffer in CONTENT rather
    // than copying its scope and address fields to every primitive subtype.
    // This also preserves the scope of typed views into mapped segments.
    fn typed_view_backing(self, code: &mut Vec<W<'static>>) {
        if self.direct_check.is_some() {
            self.flag(0, DIRECT, code);
            code.extend([W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
            self.view_backing(0, code);
            code.extend([W::Else, W::LocalGet(0), W::End]);
        } else {
            self.view_backing(0, code);
        }
    }

    pub(super) fn backing(self, object: u32, code: &mut Vec<W<'static>>) {
        let Some((direct, check)) = self.direct_check else {
            self.view_backing(object, code);
            return;
        };
        if self.character || self.integral.is_some() {
            self.view_backing(object, code);
            code.extend([
                W::RefTestNonNull(HeapType::Concrete(direct)),
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            self.view_backing(object, code);
            code.extend([
                cast(direct),
                W::StructGet {
                    struct_type_index: direct,
                    field_index: DIRECT_SCOPE,
                },
                W::Call(check),
            ]);
            self.view_backing(object, code);
            code.extend([
                cast(direct),
                W::StructGet {
                    struct_type_index: direct,
                    field_index: CONTENT,
                },
                W::Else,
            ]);
            self.view_backing(object, code);
            code.push(W::End);
        } else {
            code.extend([
                W::LocalGet(object),
                W::RefTestNonNull(HeapType::Concrete(direct)),
                W::If(BlockType::Empty),
            ]);
            super::documents::field(direct, DIRECT_SCOPE, object, code);
            code.extend([W::Call(check), W::End]);
            self.view_backing(object, code);
        }
    }

    pub(super) fn positioned_backing(self, object: u32, code: &mut Vec<W<'static>>) {
        self.backing(object, code);
        self.position_address(object, code);
    }

    pub(super) fn positioned_contents(self, object: u32, code: &mut Vec<W<'static>>) {
        self.contents(object, code);
        self.position_address(object, code);
    }

    pub(super) fn remaining(self, object: u32, code: &mut Vec<W<'static>>) {
        self.get(object, LIMIT, code);
        self.get(object, POSITION, code);
        code.push(W::I32Sub);
    }

    pub(super) fn read_only(self, object: u32, code: &mut Vec<W<'static>>) {
        self.flag(object, READ_ONLY, code);
    }

    pub(super) fn address(self, object: u32, index: u32, code: &mut Vec<W<'static>>) {
        self.get(object, OFFSET, code);
        code.extend([W::LocalGet(index), W::I32Add]);
    }

    pub(super) fn position_address(self, object: u32, code: &mut Vec<W<'static>>) {
        self.get(object, OFFSET, code);
        self.get(object, POSITION, code);
        code.push(W::I32Add);
    }

    pub(super) fn flag(self, object: u32, mask: i32, code: &mut Vec<W<'static>>) {
        self.get(object, FLAGS, code);
        code.extend([W::I32Const(mask), W::I32And]);
    }

    fn order<R: Read + Seek>(
        self,
        order: Order,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let builtin = Builtin::Nio(ByteOrder);
        let class = linker.classes.load_builtin(builtin);
        if matches!(order, Order::Name) {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::StructGet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]);
            return;
        }
        code.push(W::Call(linker.initialize(class)));
        let big = linker.object_constant(builtin, BYTE_ORDERS[0]).index;
        let little = linker.object_constant(builtin, BYTE_ORDERS[1]).index;
        match order {
            // The guest platform has little-endian Wasm memory.
            Order::Native => code.push(W::GlobalGet(little)),
            Order::Get => {
                self.flag(0, LITTLE_ENDIAN, code);
                if self.character {
                    self.flag(0, integral_buffer::BYTE_BACKED, code);
                    code.extend([W::I32Eqz, W::I32Or]);
                }
                code.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::GlobalGet(little),
                    W::Else,
                    W::GlobalGet(big),
                    W::End,
                ]);
            }
            Order::Set => {
                self.set(0, FLAGS, code, |code| {
                    self.flag(0, !LITTLE_ENDIAN, code);
                    code.extend([
                        W::LocalGet(1),
                        W::GlobalGet(big),
                        W::RefEq,
                        W::I32Eqz,
                        W::I32Const(LITTLE_ENDIAN),
                        W::I32Mul,
                        W::I32Or,
                    ]);
                });
                code.push(W::LocalGet(0));
            }
            Order::Name => unreachable!(),
        }
    }

    pub(super) fn require_writable<R: Read + Seek>(
        self,
        object: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        self.flag(object, READ_ONLY, code);
        reject(Builtin::ReadOnlyBufferException, linker, code);
    }

    fn allocate<R: Read + Seek>(
        self,
        direct: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let class = if direct {
            DirectByteBuffer
        } else {
            self.heap_class()
        };
        let exception = linker.exception(Builtin::IllegalArgumentException);
        super::arrays::check_negative(0, exception, code);
        code.extend([
            W::I32Const(-1),
            W::I32Const(0),
            W::LocalGet(0),
            W::LocalGet(0),
            W::LocalGet(0),
            W::ArrayNewDefault(self.array),
            W::I32Const(0),
            W::I32Const(if direct { DIRECT } else { self.heap_flags() }),
        ]);
        if direct {
            code.extend([W::RefNull(super::link::NULL_REF), W::I64Const(0)]);
        }
        code.push(W::StructNew(linker.builtin_instance(Builtin::Nio(class))));
        if direct {
            super::language::management::buffer_pool::allocated(false, 0, linker, code);
        }
        Vec::new()
    }

    fn wrap<R: Read + Seek>(
        self,
        range: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let length = if range { 3 } else { 1 };
        array_length(0, length, self, linker, code);
        let (position, limit) = if range {
            check_range(1, 2, length, linker, code);
            (
                W::LocalGet(1),
                vec![W::LocalGet(1), W::LocalGet(2), W::I32Add],
            )
        } else {
            (W::I32Const(0), vec![W::LocalGet(length)])
        };
        code.extend([W::I32Const(-1), position]);
        code.extend(limit);
        code.extend([
            W::LocalGet(length),
            W::LocalGet(0),
            W::I32Const(0),
            W::I32Const(self.heap_flags()),
            W::StructNew(linker.builtin_instance(Builtin::Nio(self.heap_class()))),
        ]);
        vec![ValType::I32]
    }

    fn state<R: Read + Seek>(
        self,
        operation: State,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let zero = |code: &mut Vec<W<'static>>| code.push(W::I32Const(0));
        let unmark = |code: &mut Vec<W<'static>>| code.push(W::I32Const(-1));
        match operation {
            State::Position | State::Limit => {
                let limit = matches!(operation, State::Limit);
                code.push(W::LocalGet(1));
                self.get(0, if limit { CAPACITY } else { LIMIT }, code);
                code.push(W::I32GtU);
                reject(Builtin::IllegalArgumentException, linker, code);
                if limit {
                    self.set(0, LIMIT, code, |code| code.push(W::LocalGet(1)));
                    self.get(0, POSITION, code);
                    code.extend([W::LocalGet(1), W::I32GtS, W::If(BlockType::Empty)]);
                }
                self.set(0, POSITION, code, |code| code.push(W::LocalGet(1)));
                if limit {
                    code.push(W::End);
                }
                self.get(0, MARK, code);
                code.extend([W::LocalGet(1), W::I32GtS, W::If(BlockType::Empty)]);
                self.set(0, MARK, code, unmark);
                code.push(W::End);
            }
            State::Mark => self.set(0, MARK, code, |code| self.get(0, POSITION, code)),
            State::Reset => {
                self.get(0, MARK, code);
                code.extend([W::I32Const(0), W::I32LtS]);
                reject(Builtin::InvalidMarkException, linker, code);
                self.set(0, POSITION, code, |code| self.get(0, MARK, code));
            }
            State::Clear | State::Flip | State::Rewind => {
                match operation {
                    State::Clear => self.set(0, LIMIT, code, |code| self.get(0, CAPACITY, code)),
                    State::Flip => self.set(0, LIMIT, code, |code| self.get(0, POSITION, code)),
                    _ => {}
                }
                self.set(0, POSITION, code, zero);
                self.set(0, MARK, code, unmark);
            }
        }
        code.push(W::LocalGet(0));
    }

    fn view<R: Read + Seek>(
        self,
        view: View,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let indexed = matches!(view, View::IndexedSlice | View::SubSequence);
        let (flags, start, length) = if matches!(view, View::IndexedSlice) {
            self.get(0, LIMIT, code);
            code.push(W::LocalSet(3));
            check_range(1, 2, 3, linker, code);
            (3, 1, 2)
        } else if matches!(view, View::SubSequence) {
            check_interval(1, 2, |code| self.remaining(0, code), linker, code);
            (3, 1, 2)
        } else {
            (1, 2, 3)
        };
        if self.character {
            self.get(0, FLAGS, code);
        } else {
            self.flag(0, DIRECT | READ_ONLY, code);
        }
        if matches!(view, View::ReadOnly) {
            code.extend([W::I32Const(READ_ONLY), W::I32Or]);
        }
        code.push(W::LocalSet(flags));
        let mut fields = Vec::new();
        if matches!(view, View::Slice | View::IndexedSlice) {
            if matches!(view, View::Slice) {
                self.get(0, POSITION, code);
                code.push(W::LocalSet(start));
                self.remaining(0, code);
                code.push(W::LocalSet(length));
            }
            fields.extend([
                W::I32Const(-1),
                W::I32Const(0),
                W::LocalGet(length),
                W::LocalGet(length),
            ]);
            self.get(0, CONTENT, &mut fields);
            self.get(0, OFFSET, &mut fields);
            fields.push(W::LocalGet(start));
            if self.character {
                self.flag(0, integral_buffer::BYTE_BACKED, &mut fields);
                fields.extend([W::I32Eqz, W::I32Eqz, W::I32Shl]);
            }
            fields.push(W::I32Add);
        } else if matches!(view, View::SubSequence) {
            fields.push(W::I32Const(-1));
            for index in [start, length] {
                self.get(0, POSITION, &mut fields);
                fields.extend([W::LocalGet(index), W::I32Add]);
            }
            for field in [CAPACITY, CONTENT, OFFSET] {
                self.get(0, field, &mut fields);
            }
        } else {
            for field in [MARK, POSITION, LIMIT, CAPACITY, CONTENT, OFFSET] {
                self.get(0, field, &mut fields);
            }
        }
        if self.character {
            self.flag(0, integral_buffer::BYTE_BACKED, code);
            code.push(W::If(BlockType::Empty));
            integral_buffer::new_buffer(
                integral_buffer::Kind::Char,
                flags,
                fields.clone(),
                linker,
                code,
            );
            code.extend([W::Return, W::End]);
        }
        fields.push(W::LocalGet(flags));
        if !self.character {
            // Slices and duplicates borrow the original buffer's storage.
            fields.extend([W::I32Const(ATTACHED), W::I32Or]);
        }
        let (cases, otherwise): (&[(i32, Class)], Class) = if self.character {
            (
                &[(0, HeapCharBuffer), (READ_ONLY, HeapCharBufferR)],
                StringCharBuffer,
            )
        } else {
            (
                &[
                    (0, HeapByteBuffer),
                    (READ_ONLY, HeapByteBufferR),
                    (DIRECT, DirectByteBuffer),
                ],
                DirectByteBufferR,
            )
        };
        for &(kind, class) in cases {
            code.extend([
                W::LocalGet(flags),
                W::I32Const(kind),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            code.extend(fields.iter().cloned());
            if class == DirectByteBuffer {
                direct_identity(linker, code);
            }
            code.extend([
                W::StructNew(linker.builtin_instance(Builtin::Nio(class))),
                W::Else,
            ]);
        }
        code.extend(fields);
        if otherwise == DirectByteBufferR {
            direct_identity(linker, code);
        }
        code.push(W::StructNew(
            linker.builtin_instance(Builtin::Nio(otherwise)),
        ));
        code.extend(cases.iter().map(|_| W::End));
        vec![ValType::I32; if indexed { 1 } else { 3 }]
    }

    pub(super) fn copy(self) -> W<'static> {
        W::ArrayCopy {
            array_type_index_dst: self.array,
            array_type_index_src: self.array,
        }
    }
}

fn array_length<R: Read + Seek>(
    array: u32,
    length: u32,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(array, linker, code);
    code.extend([
        W::LocalGet(array),
        cast(layout.array),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
}

pub(super) fn nonnull<R: Read + Seek>(
    object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(object), W::RefIsNull]);
    reject(Builtin::NullPointerException, linker, code);
}

fn check_range<R: Read + Seek>(
    index: u32,
    count: u32,
    limit: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(index),
        W::LocalGet(limit),
        W::I32GtU,
        W::LocalGet(count),
        W::LocalGet(limit),
        W::LocalGet(index),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    reject(Builtin::IndexOutOfBoundsException, linker, code);
}

fn check_interval<R: Read + Seek>(
    start: u32,
    end: u32,
    limit: impl FnOnce(&mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(start),
        W::LocalGet(end),
        W::I32GtU,
        W::LocalGet(end),
    ]);
    limit(code);
    code.extend([W::I32GtU, W::I32Or]);
    reject(Builtin::IndexOutOfBoundsException, linker, code);
}

fn reject<R: Read + Seek>(exception: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(exception)));
    code.push(W::End);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

// Direct buffers own packed WasmGC storage. Detach the owner's reference
// on cleanup. Outstanding views keep their own references until collected.
pub(super) fn clean_direct<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::load(l)?;
    super::documents::nonnull(1, l, c);
    layout.flag(1, DIRECT | ATTACHED, c);
    c.extend([W::I32Const(DIRECT), W::I32Ne, W::If(BlockType::Empty)]);
    super::documents::throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    layout.set(1, CONTENT, c, |c| {
        c.extend([W::I32Const(0), W::ArrayNewDefault(layout.array)])
    });
    for slot in [MARK, POSITION, LIMIT, CAPACITY, OFFSET] {
        layout.set(1, slot, c, |c| {
            c.push(W::I32Const(if slot == MARK { -1 } else { 0 }))
        });
    }
    Ok(())
}

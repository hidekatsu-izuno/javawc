//! NIO buffers and file traversal options for compiled classfiles.

mod access;
pub(super) mod char_buffer;
mod primitive;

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
const OFFSET: u32 = 5;
const FLAGS: u32 = 6;
const READ_ONLY: i32 = 1;
const DIRECT: i32 = 2;
const LITTLE_ENDIAN: i32 = 4;
const SEQUENCE: i32 = 8;
pub(super) const BYTE_ORDERS: &[&str] = &["BIG_ENDIAN", "LITTLE_ENDIAN"];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Buffer,
    ByteBuffer,
    HeapByteBuffer,
    HeapByteBufferR,
    MappedByteBuffer,
    DirectByteBuffer,
    DirectByteBufferR,
    CharBuffer,
    HeapCharBuffer,
    HeapCharBufferR,
    StringCharBuffer,
    Readable,
    ByteOrder,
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
        DirectByteBuffer,
        DirectByteBufferR,
        CharBuffer,
        HeapCharBuffer,
        HeapCharBufferR,
        StringCharBuffer,
        Readable,
        ByteOrder,
        FileVisitOption,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Buffer => "java/nio/Buffer",
            ByteBuffer => "java/nio/ByteBuffer",
            HeapByteBuffer => "java/nio/HeapByteBuffer",
            HeapByteBufferR => "java/nio/HeapByteBufferR",
            MappedByteBuffer => "java/nio/MappedByteBuffer",
            DirectByteBuffer => "java/nio/DirectByteBuffer",
            DirectByteBufferR => "java/nio/DirectByteBufferR",
            CharBuffer => "java/nio/CharBuffer",
            HeapCharBuffer => "java/nio/HeapCharBuffer",
            HeapCharBufferR => "java/nio/HeapCharBufferR",
            StringCharBuffer => "java/nio/StringCharBuffer",
            Readable => "java/lang/Readable",
            ByteOrder => "java/nio/ByteOrder",
            FileVisitOption => "java/nio/file/FileVisitOption",
        }
    }

    pub fn parent(self) -> Builtin {
        Builtin::Nio(match self {
            Buffer | ByteOrder | Readable => return Builtin::Object,
            FileVisitOption => return Builtin::Enum,
            ByteBuffer | CharBuffer => Buffer,
            HeapByteBuffer | MappedByteBuffer => ByteBuffer,
            HeapByteBufferR => HeapByteBuffer,
            DirectByteBuffer => MappedByteBuffer,
            DirectByteBufferR => DirectByteBuffer,
            HeapCharBuffer | StringCharBuffer => CharBuffer,
            HeapCharBufferR => HeapCharBuffer,
        })
    }

    pub fn access(self) -> u16 {
        match self {
            Buffer | ByteBuffer | MappedByteBuffer | CharBuffer => PUBLIC | ABSTRACT,
            Readable => PUBLIC | ABSTRACT | INTERFACE,
            ByteOrder => PUBLIC | FINAL,
            FileVisitOption => PUBLIC | FINAL | ENUM,
            _ => 0,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Buffer => &[ValType::I32; 4],
            ByteBuffer | CharBuffer => &[PAYLOAD, ValType::I32, ValType::I32],
            ByteOrder => &[PAYLOAD, ValType::I32],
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
    Character(char_buffer::Method),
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
        (ByteBuffer, "isDirect", "()Z") => Self::Flags(DIRECT, false),
        (ByteBuffer, "isReadOnly", "()Z") => Self::Flags(READ_ONLY, false),
        (ByteBuffer, "hasArray", "()Z") => Self::Flags(DIRECT | READ_ONLY, true),
        (ByteBuffer, "array", "()[B" | "()Ljava/lang/Object;") => Self::Array(false),
        (ByteBuffer, "arrayOffset", "()I") => Self::Array(true),
        (ByteBuffer, "slice", BUFFER | BYTE_BUFFER) => Self::View(View::Slice, if descriptor == BUFFER { 9 } else { 8 }),
        (ByteBuffer, "slice", BUFFER_RANGE | BYTE_BUFFER_RANGE) => Self::View(View::IndexedSlice, 13),
        (ByteBuffer, "duplicate", BUFFER | BYTE_BUFFER) => Self::View(View::Duplicate, if descriptor == BUFFER { 9 } else { 8 }),
        (ByteBuffer, "asReadOnlyBuffer", BYTE_BUFFER) => Self::View(View::ReadOnly, 8),
        (ByteBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (ByteBuffer, "order", "(Ljava/nio/ByteOrder;)Ljava/nio/ByteBuffer;") => Self::Order(Order::Set),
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
        (CharBuffer, "hasArray", "()Z") => Self::Flags(DIRECT | READ_ONLY | SEQUENCE, true),
        (CharBuffer, "array", "()[C" | "()Ljava/lang/Object;") => Self::Array(false),
        (CharBuffer, "arrayOffset", "()I") => Self::Array(true),
        (CharBuffer, "slice", BUFFER | CHAR_BUFFER) => Self::View(View::Slice, if descriptor == BUFFER { 9 } else { 8 }),
        (CharBuffer, "slice", BUFFER_RANGE | CHAR_BUFFER_RANGE) => Self::View(View::IndexedSlice, 13),
        (CharBuffer, "duplicate", BUFFER | CHAR_BUFFER) => Self::View(View::Duplicate, if descriptor == BUFFER { 9 } else { 8 }),
        (CharBuffer, "asReadOnlyBuffer", CHAR_BUFFER) => Self::View(View::ReadOnly, 8),
        (CharBuffer, "subSequence", "(II)Ljava/lang/CharSequence;" | CHAR_BUFFER_RANGE) => Self::View(View::SubSequence, 8),
        (CharBuffer, "order", BYTE_ORDER) => Self::Order(Order::Get),
        (CharBuffer, "length", "()I") => Self::Remaining(false),
        (Readable, "read", "(Ljava/nio/CharBuffer;)I") => Self::Abstract(8),
        (FileVisitOption, "values", "()[Ljava/nio/file/FileVisitOption;") => Self::FileVisitOptionValues,
        (FileVisitOption, "valueOf", "(Ljava/lang/String;)Ljava/nio/file/FileVisitOption;") => Self::FileVisitOptionByName,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if let Some((operation, release)) = access::Operation::operation(class, name, descriptor) {
            return Some(Self::Access(operation, release));
        }
        if class == ByteBuffer {
            if let Some(operation) = primitive::Operation::find(name, descriptor) {
                return Some(Self::Primitive(operation));
            }
        }
        Self::operation(class, name, descriptor).or_else(|| {
            char_buffer::Method::operation(class, name, descriptor).map(Self::Character)
        })
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(access::Operation::signatures(class))
            .chain(primitive::Operation::signatures(class))
            .chain(char_buffer::Method::operation_signatures(class))
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Abstract(release)
            | Self::State(_, release)
            | Self::View(_, release)
            | Self::Access(_, release) => release,
            Self::Character(method) => method.since(),
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract(_) => ABSTRACT,
                Self::Allocate(_)
                | Self::Wrap(_)
                | Self::Order(Order::Native)
                | Self::FileVisitOptionValues
                | Self::FileVisitOptionByName => STATIC,
                Self::Character(method) => method.access(),
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::for_storage(class == CharBuffer, linker)?;
        let locals = match self {
            Self::Abstract(_) => {
                code.push(W::Unreachable);
                Vec::new()
            }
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
                layout.flag(0, DIRECT | SEQUENCE, &mut code);
                reject(Builtin::UnsupportedOperationException, linker, &mut code);
                layout.require_writable(0, linker, &mut code);
                layout.get(0, if offset { OFFSET } else { CONTENT }, &mut code);
                Vec::new()
            }
            Self::View(view, _) => layout.view(view, linker, &mut code),
            Self::Access(operation, _) => operation.emit(layout, linker, &mut code),
            Self::Primitive(operation) => operation.emit(layout, linker, &mut code),
            Self::Character(method) => method.emit(layout, linker, &mut code)?,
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

#[derive(Clone, Copy)]
pub(super) struct Layout {
    buffer: u32,
    storage: u32,
    pub(super) array: u32,
    character: bool,
}

impl Layout {
    pub(super) fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Self::for_storage(false, linker)
    }

    fn for_storage<R: Read + Seek>(character: bool, linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            buffer: linker.classes.load_builtin(Builtin::Nio(Buffer)),
            storage: linker.classes.load_builtin(Builtin::Nio(if character {
                CharBuffer
            } else {
                ByteBuffer
            })),
            array: linker.classes.load(if character { "[C" } else { "[B" })?,
            character,
        })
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
        self.get(object, CONTENT, code);
        code.push(cast(self.array));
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

    pub(super) fn address(self, object: u32, index: u32, code: &mut Vec<W<'static>>) {
        self.get(object, OFFSET, code);
        code.extend([W::LocalGet(index), W::I32Add]);
    }

    pub(super) fn position_address(self, object: u32, code: &mut Vec<W<'static>>) {
        self.get(object, OFFSET, code);
        self.get(object, POSITION, code);
        code.push(W::I32Add);
    }

    fn flag(self, object: u32, mask: i32, code: &mut Vec<W<'static>>) {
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
            Order::Get if self.character => code.push(W::GlobalGet(little)),
            Order::Get => {
                self.flag(0, LITTLE_ENDIAN, code);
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
        } else if self.character {
            HeapCharBuffer
        } else {
            HeapByteBuffer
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
            W::I32Const(if direct { DIRECT } else { 0 }),
            W::StructNew(linker.builtin_instance(Builtin::Nio(class))),
        ]);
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
            W::I32Const(0),
            W::StructNew(linker.builtin_instance(Builtin::Nio(if self.character {
                HeapCharBuffer
            } else {
                HeapByteBuffer
            }))),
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
        self.flag(0, DIRECT | READ_ONLY | SEQUENCE, code);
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
            self.address(0, start, &mut fields);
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
        fields.push(W::LocalGet(flags));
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
            code.extend([
                W::StructNew(linker.builtin_instance(Builtin::Nio(class))),
                W::Else,
            ]);
        }
        code.extend(fields);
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

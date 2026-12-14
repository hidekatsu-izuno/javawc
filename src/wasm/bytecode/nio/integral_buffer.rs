//! Numeric buffers backed by primitive arrays or ordered byte views.

pub(super) mod values;

use super::{
    CAPACITY, CONTENT, Class, DIRECT, FLAGS, LIMIT, LITTLE_ENDIAN, Layout, MARK, OFFSET, POSITION,
    READ_ONLY, View, access::advance, array_length, cast, check_range, primitive::packed_access,
    reject,
};
use crate::wasm::bytecode::{exceptions::Builtin, link::Linker};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) const BYTE_BACKED: i32 = 16;
const BUFFER: &str = "()Ljava/nio/Buffer;";
const BUFFER_RANGE: &str = "(II)Ljava/nio/Buffer;";

use Class::*;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl Kind {
    fn primitive(self) -> super::primitive::Kind {
        use super::primitive::Kind as Primitive;
        match self {
            Self::Char => Primitive::Char,
            Self::Short => Primitive::Short,
            Self::Int => Primitive::Int,
            Self::Long => Primitive::Long,
            Self::Float => Primitive::Float,
            Self::Double => Primitive::Double,
        }
    }

    fn width(self) -> i32 {
        self.primitive().width()
    }

    fn load(self, array: u32) -> W<'static> {
        match self {
            Self::Char => W::ArrayGetU(array),
            Self::Short => W::ArrayGetS(array),
            _ => W::ArrayGet(array),
        }
    }

    fn value(self) -> ValType {
        match self {
            Self::Char => ValType::I32,
            Self::Short => ValType::I32,
            Self::Float => ValType::F32,
            Self::Double => ValType::F64,
            Self::Int => ValType::I32,
            Self::Long => ValType::I64,
        }
    }

    fn builtin(self) -> Builtin {
        Builtin::Nio(match self {
            Self::Char => CharBuffer,
            Self::Short => ShortBuffer,
            Self::Float => FloatBuffer,
            Self::Double => DoubleBuffer,
            Self::Int => IntBuffer,
            Self::Long => LongBuffer,
        })
    }

    fn indexed_get(self) -> &'static str {
        match self {
            Self::Char => "(I)C",
            Self::Short => "(I)S",
            Self::Float => "(I)F",
            Self::Double => "(I)D",
            Self::Int => "(I)I",
            Self::Long => "(I)J",
        }
    }

    fn indexed_put(self) -> &'static str {
        match self {
            Self::Char => "(IC)Ljava/nio/CharBuffer;",
            Self::Short => "(IS)Ljava/nio/ShortBuffer;",
            Self::Float => "(IF)Ljava/nio/FloatBuffer;",
            Self::Double => "(ID)Ljava/nio/DoubleBuffer;",
            Self::Int => "(II)Ljava/nio/IntBuffer;",
            Self::Long => "(IJ)Ljava/nio/LongBuffer;",
        }
    }

    pub(super) fn heap(self) -> Class {
        match self {
            Self::Char => HeapCharBuffer,
            Self::Short => HeapShortBuffer,
            Self::Float => HeapFloatBuffer,
            Self::Double => HeapDoubleBuffer,
            Self::Int => HeapIntBuffer,
            Self::Long => HeapLongBuffer,
        }
    }
}

#[derive(Clone, Copy)]
enum Operation {
    FromByteBuffer,
    View(View, u16),
    Element {
        write: bool,
        indexed: bool,
    },
    Array {
        write: bool,
        indexed: bool,
        range: bool,
    },
    Compact,
    Value(values::Operation),
}

macro_rules! methods {
    ($class:ident, $as_buffer:literal, $result:literal, $slice:literal, $get:literal, $indexed_get:literal,
     $put:literal, $indexed_put:literal, $array:literal, $array_range:literal, $index_array:literal,
     $index_range:literal, $compare:literal, $transfer:literal, $index_transfer:literal) => {
        runtime_methods! {
            class, name, descriptor => Operation;
            (ByteBuffer, $as_buffer, $result) => Operation::FromByteBuffer,
            ($class, "slice", BUFFER | $result) => Operation::View(View::Slice, if descriptor == BUFFER { 9 } else { 8 }),
            ($class, "slice", BUFFER_RANGE | $slice) => Operation::View(View::IndexedSlice, 13),
            ($class, "duplicate", BUFFER | $result) => Operation::View(View::Duplicate, if descriptor == BUFFER { 9 } else { 8 }),
            ($class, "asReadOnlyBuffer", $result) => Operation::View(View::ReadOnly, 8),
            ($class, "get", $get | $indexed_get) => Operation::Element { write: false, indexed: descriptor == $indexed_get },
            ($class, "put", $put | $indexed_put) =>
                Operation::Element { write: true, indexed: descriptor == $indexed_put },
            ($class, "get" | "put", $array | $array_range) =>
                Operation::Array { write: name == "put", indexed: false, range: descriptor == $array_range },
            ($class, "get" | "put", $index_array | $index_range) =>
                Operation::Array { write: name == "put", indexed: true, range: descriptor == $index_range },
            ($class, "compact", $result) => Operation::Compact,
            ($class, "equals", "(Ljava/lang/Object;)Z") => Operation::Value(values::Operation::Equals),
            ($class, "compareTo", $compare | "(Ljava/lang/Object;)I") =>
                Operation::Value(values::Operation::Compare { bridge: descriptor == "(Ljava/lang/Object;)I" }),
            ($class, "mismatch", $compare) => Operation::Value(values::Operation::Mismatch),
            ($class, "hashCode", "()I") => Operation::Value(values::Operation::Hash),
            ($class, "toString", "()Ljava/lang/String;") => Operation::Value(values::Operation::Text),
            ($class, "put", $transfer | $index_transfer) =>
                Operation::Value(values::Operation::PutBuffer { indexed: descriptor == $index_transfer }),
        }
    };
}

struct IntMethods;
impl IntMethods {
    methods!(
        IntBuffer,
        "asIntBuffer",
        "()Ljava/nio/IntBuffer;",
        "(II)Ljava/nio/IntBuffer;",
        "()I",
        "(I)I",
        "(I)Ljava/nio/IntBuffer;",
        "(II)Ljava/nio/IntBuffer;",
        "([I)Ljava/nio/IntBuffer;",
        "([III)Ljava/nio/IntBuffer;",
        "(I[I)Ljava/nio/IntBuffer;",
        "(I[III)Ljava/nio/IntBuffer;",
        "(Ljava/nio/IntBuffer;)I",
        "(Ljava/nio/IntBuffer;)Ljava/nio/IntBuffer;",
        "(ILjava/nio/IntBuffer;II)Ljava/nio/IntBuffer;"
    );
}

struct ShortMethods;
impl ShortMethods {
    methods!(
        ShortBuffer,
        "asShortBuffer",
        "()Ljava/nio/ShortBuffer;",
        "(II)Ljava/nio/ShortBuffer;",
        "()S",
        "(I)S",
        "(S)Ljava/nio/ShortBuffer;",
        "(IS)Ljava/nio/ShortBuffer;",
        "([S)Ljava/nio/ShortBuffer;",
        "([SII)Ljava/nio/ShortBuffer;",
        "(I[S)Ljava/nio/ShortBuffer;",
        "(I[SII)Ljava/nio/ShortBuffer;",
        "(Ljava/nio/ShortBuffer;)I",
        "(Ljava/nio/ShortBuffer;)Ljava/nio/ShortBuffer;",
        "(ILjava/nio/ShortBuffer;II)Ljava/nio/ShortBuffer;"
    );
}

struct FloatMethods;
impl FloatMethods {
    methods!(
        FloatBuffer,
        "asFloatBuffer",
        "()Ljava/nio/FloatBuffer;",
        "(II)Ljava/nio/FloatBuffer;",
        "()F",
        "(I)F",
        "(F)Ljava/nio/FloatBuffer;",
        "(IF)Ljava/nio/FloatBuffer;",
        "([F)Ljava/nio/FloatBuffer;",
        "([FII)Ljava/nio/FloatBuffer;",
        "(I[F)Ljava/nio/FloatBuffer;",
        "(I[FII)Ljava/nio/FloatBuffer;",
        "(Ljava/nio/FloatBuffer;)I",
        "(Ljava/nio/FloatBuffer;)Ljava/nio/FloatBuffer;",
        "(ILjava/nio/FloatBuffer;II)Ljava/nio/FloatBuffer;"
    );
}

struct DoubleMethods;
impl DoubleMethods {
    methods!(
        DoubleBuffer,
        "asDoubleBuffer",
        "()Ljava/nio/DoubleBuffer;",
        "(II)Ljava/nio/DoubleBuffer;",
        "()D",
        "(I)D",
        "(D)Ljava/nio/DoubleBuffer;",
        "(ID)Ljava/nio/DoubleBuffer;",
        "([D)Ljava/nio/DoubleBuffer;",
        "([DII)Ljava/nio/DoubleBuffer;",
        "(I[D)Ljava/nio/DoubleBuffer;",
        "(I[DII)Ljava/nio/DoubleBuffer;",
        "(Ljava/nio/DoubleBuffer;)I",
        "(Ljava/nio/DoubleBuffer;)Ljava/nio/DoubleBuffer;",
        "(ILjava/nio/DoubleBuffer;II)Ljava/nio/DoubleBuffer;"
    );
}

struct LongMethods;
impl LongMethods {
    methods!(
        LongBuffer,
        "asLongBuffer",
        "()Ljava/nio/LongBuffer;",
        "(II)Ljava/nio/LongBuffer;",
        "()J",
        "(I)J",
        "(J)Ljava/nio/LongBuffer;",
        "(IJ)Ljava/nio/LongBuffer;",
        "([J)Ljava/nio/LongBuffer;",
        "([JII)Ljava/nio/LongBuffer;",
        "(I[J)Ljava/nio/LongBuffer;",
        "(I[JII)Ljava/nio/LongBuffer;",
        "(Ljava/nio/LongBuffer;)I",
        "(Ljava/nio/LongBuffer;)Ljava/nio/LongBuffer;",
        "(ILjava/nio/LongBuffer;II)Ljava/nio/LongBuffer;"
    );
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    kind: Kind,
    operation: Operation,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        IntMethods::operation(class, name, descriptor)
            .map(|operation| Self {
                kind: Kind::Int,
                operation,
            })
            .or_else(|| {
                ShortMethods::operation(class, name, descriptor).map(|operation| Self {
                    kind: Kind::Short,
                    operation,
                })
            })
            .or_else(|| {
                FloatMethods::operation(class, name, descriptor).map(|operation| Self {
                    kind: Kind::Float,
                    operation,
                })
            })
            .or_else(|| {
                DoubleMethods::operation(class, name, descriptor).map(|operation| Self {
                    kind: Kind::Double,
                    operation,
                })
            })
            .or_else(|| {
                LongMethods::operation(class, name, descriptor).map(|operation| Self {
                    kind: Kind::Long,
                    operation,
                })
            })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        IntMethods::operation_signatures(class)
            .chain(LongMethods::operation_signatures(class))
            .chain(ShortMethods::operation_signatures(class))
            .chain(FloatMethods::operation_signatures(class))
            .chain(DoubleMethods::operation_signatures(class))
    }

    pub(super) fn bridge(self) -> bool {
        matches!(
            self.operation,
            Operation::Value(values::Operation::Compare { bridge: true })
        )
    }

    pub(super) fn since(self) -> u16 {
        match self.operation {
            Operation::View(_, release) => release,
            Operation::Array { indexed: true, .. } => 13,
            Operation::Value(operation) => operation.since(),
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> anyhow::Result<Vec<ValType>> {
        Ok(match self.operation {
            Operation::FromByteBuffer => from_byte_buffer(self.kind, layout, linker, code),
            Operation::View(view, _) => view_buffer(self.kind, layout, view, linker, code),
            Operation::Element { write, indexed } => {
                element(self.kind, layout, write, indexed, linker, code)?
            }
            Operation::Array {
                write,
                indexed,
                range,
            } => array(self.kind, layout, write, indexed, range, linker, code)?,
            Operation::Compact => compact(self.kind, layout, linker, code)?,
            Operation::Value(operation) => operation.emit(layout, linker, code)?,
        })
    }
}

pub(super) fn from_byte_buffer<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    // Keep the storage object in the view. For mapped buffers this retains
    // the mapping independently of the originating channel and byte buffer.
    layout.remaining(0, code);
    code.extend([W::I32Const(kind.width()), W::I32DivU, W::LocalSet(1)]);
    layout.flag(0, READ_ONLY | DIRECT | LITTLE_ENDIAN, code);
    code.extend([W::I32Const(BYTE_BACKED), W::I32Or, W::LocalSet(2)]);
    let mut fields = vec![
        W::I32Const(-1),
        W::I32Const(0),
        W::LocalGet(1),
        W::LocalGet(1),
    ];
    layout.get(0, CONTENT, &mut fields);
    layout.position_address(0, &mut fields);
    new_buffer(kind, 2, fields, linker, code);
    vec![ValType::I32; 2]
}

fn view_buffer<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    view: View,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let mut fields = Vec::new();
    let mut add_read_only = false;
    match view {
        View::Slice | View::IndexedSlice => {
            if matches!(view, View::IndexedSlice) {
                layout.get(0, LIMIT, code);
                code.push(W::LocalSet(3));
                check_range(1, 2, 3, linker, code);
            } else {
                layout.get(0, POSITION, code);
                code.push(W::LocalSet(1));
                layout.remaining(0, code);
                code.push(W::LocalSet(2));
            }
            fields.extend([
                W::I32Const(-1),
                W::I32Const(0),
                W::LocalGet(2),
                W::LocalGet(2),
            ]);
            layout.get(0, CONTENT, &mut fields);
            layout.get(0, OFFSET, &mut fields);
            layout.flag(0, BYTE_BACKED, &mut fields);
            fields.extend([
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(1),
                W::I32Const(kind.width()),
                W::I32Mul,
                W::Else,
                W::LocalGet(1),
                W::End,
                W::I32Add,
            ]);
        }
        View::Duplicate | View::ReadOnly => {
            for field in [MARK, POSITION, LIMIT, CAPACITY, CONTENT, OFFSET] {
                layout.get(0, field, &mut fields);
            }
            add_read_only = matches!(view, View::ReadOnly);
        }
        View::SubSequence => unreachable!("numeric buffers have no character subsequence"),
    }
    layout.get(0, FLAGS, code);
    if add_read_only {
        code.extend([W::I32Const(READ_ONLY), W::I32Or]);
    }
    let (flags, locals) = match view {
        View::Slice => (3, 3),
        View::IndexedSlice => (3, 1),
        _ => (1, 1),
    };
    code.push(W::LocalSet(flags));
    new_buffer(kind, flags, fields, linker, code);
    vec![ValType::I32; locals]
}

pub(super) fn new_buffer<R: Read + Seek>(
    kind: Kind,
    flags: u32,
    mut fields: Vec<W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    // Keep the exact heap, byte order, direct, and read-only view classes.
    let flags_by_class = [
        LITTLE_ENDIAN,
        LITTLE_ENDIAN | READ_ONLY,
        BYTE_BACKED,
        BYTE_BACKED | LITTLE_ENDIAN,
        BYTE_BACKED | READ_ONLY,
        BYTE_BACKED | READ_ONLY | LITTLE_ENDIAN,
        BYTE_BACKED | DIRECT,
        BYTE_BACKED | DIRECT | LITTLE_ENDIAN,
        BYTE_BACKED | DIRECT | READ_ONLY,
    ];
    let classes = match kind {
        Kind::Char => [
            HeapCharBuffer,
            HeapCharBufferR,
            ByteBufferAsCharBufferB,
            ByteBufferAsCharBufferL,
            ByteBufferAsCharBufferRB,
            ByteBufferAsCharBufferRL,
            DirectCharBufferS,
            DirectCharBufferU,
            DirectCharBufferRS,
            DirectCharBufferRU,
        ],
        Kind::Short => [
            HeapShortBuffer,
            HeapShortBufferR,
            ByteBufferAsShortBufferB,
            ByteBufferAsShortBufferL,
            ByteBufferAsShortBufferRB,
            ByteBufferAsShortBufferRL,
            DirectShortBufferS,
            DirectShortBufferU,
            DirectShortBufferRS,
            DirectShortBufferRU,
        ],
        Kind::Int => [
            HeapIntBuffer,
            HeapIntBufferR,
            ByteBufferAsIntBufferB,
            ByteBufferAsIntBufferL,
            ByteBufferAsIntBufferRB,
            ByteBufferAsIntBufferRL,
            DirectIntBufferS,
            DirectIntBufferU,
            DirectIntBufferRS,
            DirectIntBufferRU,
        ],
        Kind::Long => [
            HeapLongBuffer,
            HeapLongBufferR,
            ByteBufferAsLongBufferB,
            ByteBufferAsLongBufferL,
            ByteBufferAsLongBufferRB,
            ByteBufferAsLongBufferRL,
            DirectLongBufferS,
            DirectLongBufferU,
            DirectLongBufferRS,
            DirectLongBufferRU,
        ],
        Kind::Float => [
            HeapFloatBuffer,
            HeapFloatBufferR,
            ByteBufferAsFloatBufferB,
            ByteBufferAsFloatBufferL,
            ByteBufferAsFloatBufferRB,
            ByteBufferAsFloatBufferRL,
            DirectFloatBufferS,
            DirectFloatBufferU,
            DirectFloatBufferRS,
            DirectFloatBufferRU,
        ],
        Kind::Double => [
            HeapDoubleBuffer,
            HeapDoubleBufferR,
            ByteBufferAsDoubleBufferB,
            ByteBufferAsDoubleBufferL,
            ByteBufferAsDoubleBufferRB,
            ByteBufferAsDoubleBufferRL,
            DirectDoubleBufferS,
            DirectDoubleBufferU,
            DirectDoubleBufferRS,
            DirectDoubleBufferRU,
        ],
    };
    fields.push(W::LocalGet(flags));
    for (expected, class) in flags_by_class.into_iter().zip(classes) {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(expected),
            W::I32Eq,
            W::If(BlockType::Result(super::PAYLOAD)),
        ]);
        code.extend(fields.iter().cloned());
        code.extend([
            W::StructNew(linker.builtin_instance(Builtin::Nio(class))),
            W::Else,
        ]);
    }
    code.extend(fields);
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Nio(classes[flags_by_class.len()])),
    ));
    code.extend(flags_by_class.iter().map(|_| W::End));
}

pub(super) struct PackedLocals {
    array: u32,
    address: u32,
    little: u32,
    bits: u32,
}

impl PackedLocals {
    pub(super) const TYPES: [ValType; 4] =
        [super::PAYLOAD, ValType::I32, ValType::I32, ValType::I64];

    pub(super) fn new(start: u32) -> Self {
        Self {
            array: start,
            address: start + 1,
            little: start + 2,
            bits: start + 3,
        }
    }

    pub(super) fn access<R: Read + Seek>(
        &self,
        kind: Kind,
        layout: Layout,
        bytes: u32,
        receiver: u32,
        index: W<'static>,
        write: Option<Vec<W<'static>>>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        layout.get(receiver, CONTENT, code);
        code.push(W::LocalSet(self.array));
        layout.get(receiver, OFFSET, code);
        code.extend([
            index,
            W::I32Const(kind.width()),
            W::I32Mul,
            W::I32Add,
            W::LocalSet(self.address),
        ]);
        layout.flag(receiver, LITTLE_ENDIAN, code);
        code.push(W::LocalSet(self.little));
        let bits = write.map(|value| {
            code.extend(value);
            kind.primitive().to_bits(code);
            code.push(W::LocalSet(self.bits));
            self.bits
        });
        super::mapping::test(layout, receiver, code);
        code.push(W::If(if bits.is_some() {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I64)
        }));
        super::mapping::bits(
            layout,
            receiver,
            |code| code.push(W::LocalGet(self.address)),
            kind.width(),
            W::LocalGet(self.little),
            [bits.map(W::LocalGet).unwrap_or(W::I64Const(0))],
            bits.is_some(),
            linker,
            code,
        );
        code.push(W::Else);
        packed_access(
            bytes,
            self.array,
            self.address,
            self.little,
            bits,
            kind.width(),
            code,
        );
        code.push(W::End);
        if bits.is_none() {
            kind.primitive().from_bits(code);
        }
    }
}

pub(super) fn element<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    write: bool,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let argument_count = 1 + u32::from(write) + u32::from(indexed);
    let index = if indexed { 1 } else { argument_count };
    let value = if indexed { 2 } else { 1 };
    let packed = PackedLocals::new(argument_count + u32::from(!indexed));
    let bytes = linker.classes.load("[B")?;
    if write {
        layout.require_writable(0, linker, code);
    }
    if indexed {
        code.push(W::LocalGet(index));
        layout.get(0, LIMIT, code);
        code.push(W::I32GeU);
        reject(Builtin::IndexOutOfBoundsException, linker, code);
    } else {
        layout.get(0, POSITION, code);
        code.push(W::LocalSet(index));
        layout.remaining(0, code);
        code.push(W::I32Eqz);
        reject(transfer_failure(write), linker, code);
    }
    layout.flag(0, BYTE_BACKED, code);
    code.push(W::If(if write {
        BlockType::Empty
    } else {
        BlockType::Result(kind.value())
    }));
    packed.access(
        kind,
        layout,
        bytes,
        0,
        W::LocalGet(index),
        write.then(|| vec![W::LocalGet(value)]),
        linker,
        code,
    );
    code.push(W::Else);
    layout.contents(0, code);
    layout.address(0, index, code);
    if write {
        code.extend([W::LocalGet(value), W::ArraySet(layout.array)]);
    } else {
        code.push(kind.load(layout.array));
    }
    code.push(W::End);
    if !indexed {
        advance(layout, 0, W::I32Const(1), code);
    }
    if write {
        code.push(W::LocalGet(0));
    }
    let mut locals = vec![ValType::I32; usize::from(!indexed)];
    locals.extend(PackedLocals::TYPES);
    Ok(locals)
}

pub(super) fn array<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    write: bool,
    indexed: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let raw_array = 1 + u32::from(indexed);
    let argument_count = raw_array + 1 + 2 * u32::from(range);
    let array_length_local = argument_count;
    let offset = if range {
        W::LocalGet(raw_array + 1)
    } else {
        W::I32Const(0)
    };
    let count = if range {
        raw_array + 2
    } else {
        array_length_local
    };
    let limit = argument_count + 1;
    let start = if indexed { 1 } else { argument_count + 2 };
    let progress = argument_count + 3;
    let index = argument_count + 4;
    let packed = PackedLocals::new(argument_count + 5);
    let bytes = linker.classes.load("[B")?;
    if write && range {
        layout.require_writable(0, linker, code);
    }
    if indexed && range {
        layout.get(0, LIMIT, code);
        code.push(W::LocalSet(limit));
        check_range(start, count, limit, linker, code);
    }
    array_length(raw_array, array_length_local, layout, linker, code);
    if write && !range {
        layout.require_writable(0, linker, code);
    }
    if range {
        check_range(raw_array + 1, count, array_length_local, linker, code);
    }
    if indexed && !range {
        layout.get(0, LIMIT, code);
        code.push(W::LocalSet(limit));
        check_range(start, count, limit, linker, code);
    }
    if !indexed {
        layout.get(0, POSITION, code);
        code.push(W::LocalSet(start));
        code.push(W::LocalGet(count));
        layout.remaining(0, code);
        code.push(W::I32GtU);
        reject(transfer_failure(write), linker, code);
    }
    let raw = [W::LocalGet(raw_array), cast(layout.array), offset.clone()];
    layout.flag(0, BYTE_BACKED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(progress),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(start),
        W::LocalGet(progress),
        W::I32Add,
        W::LocalSet(index),
    ]);
    let mut entry = raw.to_vec();
    entry.extend([W::LocalGet(progress), W::I32Add]);
    let value = if write {
        entry.push(kind.load(layout.array));
        Some(entry)
    } else {
        code.extend(entry);
        None
    };
    packed.access(
        kind,
        layout,
        bytes,
        0,
        W::LocalGet(index),
        value,
        linker,
        code,
    );
    if !write {
        code.push(W::ArraySet(layout.array));
    }
    code.extend([
        W::LocalGet(progress),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(progress),
        W::Br(0),
        W::End,
        W::End,
        W::Else,
    ]);
    if !write {
        code.extend(raw.clone());
    }
    layout.contents(0, code);
    layout.address(0, start, code);
    if write {
        code.extend(raw);
    }
    code.extend([W::LocalGet(count), layout.copy(), W::End]);
    if !indexed {
        advance(layout, 0, W::LocalGet(count), code);
    }
    code.push(W::LocalGet(0));
    let mut locals = vec![ValType::I32; 5];
    locals.extend(PackedLocals::TYPES);
    Ok(locals)
}

// Same-order byte views can copy the underlying bytes directly. Use the
// overlap-safe native copy when either endpoint is a file mapping.
fn copy_backing<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    bytes: u32,
    source: (u32, &[W<'static>]),
    target: (u32, &[W<'static>]),
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    super::mapping::test(layout, source.0, code);
    if target.0 != source.0 {
        super::mapping::test(layout, target.0, code);
        code.push(W::I32Or);
    }
    code.push(W::If(BlockType::Empty));
    for mapped in [true, false] {
        let operands = if mapped {
            [source, target]
        } else {
            [target, source]
        };
        for (object, index) in operands {
            layout.backing(object, code);
            if !mapped {
                code.push(cast(bytes));
            }
            layout.get(object, OFFSET, code);
            code.extend(index.iter().cloned());
            code.extend([W::I32Const(kind.width()), W::I32Mul, W::I32Add]);
        }
        code.extend([W::LocalGet(length), W::I32Const(kind.width()), W::I32Mul]);
        if mapped {
            super::mapping::copy_bytes(linker, code);
            code.push(W::Else);
        } else {
            code.extend([
                W::ArrayCopy {
                    array_type_index_dst: bytes,
                    array_type_index_src: bytes,
                },
                W::End,
            ]);
        }
    }
}

pub(super) fn compact<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    layout.require_writable(0, linker, code);
    layout.remaining(0, code);
    code.push(W::LocalSet(1));
    layout.flag(0, BYTE_BACKED, code);
    code.push(W::If(BlockType::Empty));
    let mut position = Vec::new();
    layout.get(0, POSITION, &mut position);
    copy_backing(
        kind,
        layout,
        bytes,
        (0, &position),
        (0, &[W::I32Const(0)]),
        1,
        linker,
        code,
    );
    code.push(W::Else);
    layout.contents(0, code);
    layout.get(0, OFFSET, code);
    layout.contents(0, code);
    layout.position_address(0, code);
    code.extend([W::LocalGet(1), layout.copy(), W::End]);
    layout.set(0, POSITION, code, |code| code.push(W::LocalGet(1)));
    layout.set(0, LIMIT, code, |code| layout.get(0, CAPACITY, code));
    layout.set(0, MARK, code, |code| code.push(W::I32Const(-1)));
    code.push(W::LocalGet(0));
    Ok(vec![ValType::I32])
}

fn transfer_failure(write: bool) -> Builtin {
    if write {
        Builtin::BufferOverflowException
    } else {
        Builtin::BufferUnderflowException
    }
}

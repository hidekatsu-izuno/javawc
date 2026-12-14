//! SegmentAllocator defaults for scalar carriers and primitive varargs.
use super::*;
use crate::java::classfile::VARARGS;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Scalar(Primitive),
    Array(Primitive),
}

type Entry = (&'static str, &'static str, Op);

// Java exposes no boolean overload and the address carrier is a MemorySegment.
macro_rules! overloads {
    ($(($kind:ident, $descriptor:literal)),* $(,)?) => {
        const ENTRIES: &[Entry] = &[$(
            ("allocateFrom", concat!("(Ljava/lang/foreign/ValueLayout$Of", stringify!($kind), ";",
                $descriptor, ")Ljava/lang/foreign/MemorySegment;"), Op::Scalar(Primitive::$kind)),
            ("allocateFrom", concat!("(Ljava/lang/foreign/ValueLayout$Of", stringify!($kind), ";[",
                $descriptor, ")Ljava/lang/foreign/MemorySegment;"), Op::Array(Primitive::$kind)),
        )*];
    };
}
overloads! {
    (Byte, "B"), (Char, "C"), (Short, "S"), (Int, "I"),
    (Float, "F"), (Long, "J"), (Double, "D"),
}

pub(super) fn entries(class: Class) -> impl Iterator<Item = Entry> {
    let methods = if matches!(class, Allocator | ArenaImpl | SliceAllocator | Heap) {
        ENTRIES
    } else {
        &[]
    };
    methods.iter().copied()
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Scalar(_) => PUBLIC,
            Self::Array(_) => PUBLIC | VARARGS,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        _class: u32,
        linker: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const DEST: u32 = 3;
        const INDEX: u32 = 4;
        const COUNT: u32 = 5;
        const WIDTH: u32 = 6;
        const ALIGNMENT: u32 = 7;

        let (p, array) = match self {
            Self::Scalar(p) => (p, None),
            Self::Array(p) => (
                p,
                Some(linker.classes.load(&format!("[{}", p.descriptor()))?),
            ),
        };
        let size = virtual_call(Builtin::Foreign(Layout), "byteSize", "()J", linker)?;
        let align = virtual_call(Builtin::Foreign(Layout), "byteAlignment", "()J", linker)?;
        let allocate = virtual_call(
            Builtin::Foreign(Allocator),
            "allocate",
            "(JJ)Ljava/lang/foreign/MemorySegment;",
            linker,
        )?;
        // Scalar writes may use over-aligned layouts, indexed writes may not.
        let segment = Builtin::Foreign(Segment);
        let write = virtual_call(
            segment,
            if array.is_some() { "setAtIndex" } else { "set" },
            &format!("(L{};J{})V", Of(p).name(), p.descriptor()),
            linker,
        )?;
        if array.is_some() {
            nonnull(2, linker, c);
        }
        nonnull(1, linker, c);
        c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(size)]);
        if let Some(ty) = array {
            // A Java array has an int length and every carrier is at most 8 bytes.
            c.extend([
                W::LocalTee(WIDTH),
                W::LocalGet(2),
                cast(ty),
                W::ArrayLen,
                W::LocalTee(COUNT),
                W::I64ExtendI32U,
                W::I64Mul,
            ]);
        }
        c.extend([W::LocalGet(1), W::Call(align)]);
        if array.is_some() {
            c.push(W::LocalTee(ALIGNMENT));
        }
        c.extend([W::Call(allocate), W::LocalSet(DEST)]);
        nonnull(DEST, linker, c);
        let Some(ty) = array else {
            c.extend([
                W::LocalGet(DEST),
                W::LocalGet(1),
                W::I64Const(0),
                W::LocalGet(2),
                W::Call(write),
                W::LocalGet(DEST),
            ]);
            return Ok(vec![PAYLOAD]);
        };

        // MemorySegment.copy validates the whole destination before copying,
        // including for a zero-length array or a custom allocator.
        c.extend([W::LocalGet(ALIGNMENT), W::LocalGet(WIDTH), W::I64GtU]);
        reject(Builtin::IllegalArgumentException, linker, c);
        c.extend([
            W::LocalGet(DEST),
            W::Call(virtual_call(segment, "maxByteAlignment", "()J", linker)?),
            W::LocalGet(ALIGNMENT),
            W::I64LtU,
        ]);
        reject(Builtin::IllegalArgumentException, linker, c);
        c.extend([
            W::LocalGet(DEST),
            W::Call(virtual_call(segment, "isReadOnly", "()Z", linker)?),
        ]);
        reject(Builtin::IllegalArgumentException, linker, c);
        c.extend([
            W::LocalGet(DEST),
            W::Call(virtual_call(segment, "byteSize", "()J", linker)?),
            W::LocalGet(COUNT),
            W::I64ExtendI32U,
            W::LocalGet(WIDTH),
            W::I64Mul,
            W::I64LtU,
        ]);
        reject(Builtin::IndexOutOfBoundsException, linker, c);
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(COUNT),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(DEST),
            W::LocalGet(1),
            W::LocalGet(INDEX),
            W::I64ExtendI32U,
            W::LocalGet(2),
            cast(ty),
            W::LocalGet(INDEX),
            match p {
                Primitive::Byte | Primitive::Short => W::ArrayGetS(ty),
                Primitive::Char => W::ArrayGetU(ty),
                _ => W::ArrayGet(ty),
            },
            W::Call(write),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(DEST),
        ]);
        Ok(vec![
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I64,
            ValType::I64,
        ])
    }
}

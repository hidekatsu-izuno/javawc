//! Zero-copy conversions between NIO buffers and memory segments.
use super::*;
use crate::wasm::bytecode::nio;
use wasm_encoder::HeapType;

pub(super) fn of_buffer<R: Read + Seek>(
    heap: u32,
    linker: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([W::LocalGet(0), W::RefIsNull]);
    reject_message(
        Builtin::NullPointerException,
        r#"Cannot invoke "java.nio.Buffer.scaleShifts()" because "buffer" is null"#,
        linker,
        c,
    );
    use nio::Class::*;
    const START: u32 = 1;
    const LENGTH: u32 = 2;
    const RO: u32 = 3;
    const DIRECT: u32 = 4;
    const STORAGE: u32 = 5;
    let bytes = nio::Layout::load(linker)?;
    // Keep the owning direct buffer for lazy scope and address initialization.
    c.push(W::Block(BlockType::Empty));
    for (kind, width) in [
        (ByteBuffer, 1),
        (CharBuffer, 2),
        (ShortBuffer, 2),
        (IntBuffer, 4),
        (FloatBuffer, 4),
        (LongBuffer, 8),
        (DoubleBuffer, 8),
    ] {
        let ty = linker.classes.load_builtin(Builtin::Nio(kind));
        let layout = nio::Layout::for_storage(kind, linker)?;
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::If(BlockType::Empty),
        ]);
        if kind == CharBuffer {
            layout.flag(0, nio::SEQUENCE, c);
            reject_message(
                Builtin::IllegalArgumentException,
                "The provided heap buffer is not backed by an array.",
                linker,
                c,
            );
        }
        // Slice offsets count elements for array storage and bytes for a
        // ByteBuffer view. Positions and limits always count elements.
        layout.get(0, nio::OFFSET, c);
        if width != 1 {
            c.extend([W::I32Const(1), W::I32Const(width)]);
            layout.flag(0, nio::BYTE_BACKED, c);
            c.extend([W::Select, W::I32Mul]);
        }
        layout.get(0, nio::POSITION, c);
        c.extend([W::I32Const(width), W::I32Mul, W::I32Add, W::LocalSet(START)]);
        layout.remaining(0, c);
        c.extend([W::I32Const(width), W::I32Mul, W::LocalSet(LENGTH)]);
        layout.read_only(0, c);
        c.push(W::LocalSet(RO));
        layout.flag(0, nio::DIRECT, c);
        c.push(W::LocalSet(DIRECT));
        layout.view_backing(0, c);
        c.push(W::LocalSet(STORAGE));
        if width != 1 {
            c.extend([
                W::LocalGet(DIRECT),
                W::If(BlockType::Empty),
                W::LocalGet(STORAGE),
                W::LocalSet(0),
            ]);
            bytes.view_backing(0, c);
            // Typed views retain storage and scope but lose the mapping's
            // file controls. Share the externref, not a copy of its bytes.
            let mapped = linker.builtin_instance(Builtin::Nio(MappedStorage));
            c.extend([
                W::LocalTee(STORAGE),
                W::RefTestNonNull(HeapType::Concrete(mapped)),
                W::If(BlockType::Empty),
            ]);
            field(mapped, 0, STORAGE, c);
            field(mapped, 1, STORAGE, c);
            c.extend([
                W::I32Const(0),
                W::StructNew(mapped),
                W::LocalSet(STORAGE),
                W::End,
                W::End,
            ]);
        }
        c.extend([W::Br(1), W::End]);
    }
    throw(Builtin::UnsupportedOperationException, linker, c);
    c.extend([
        W::End,
        W::LocalGet(DIRECT),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for direct in [true, false] {
        for local in [STORAGE, START, LENGTH, RO] {
            c.push(W::LocalGet(local));
        }
        if direct {
            nio::direct_identity(linker, c);
        } else {
            c.push(W::LocalGet(STORAGE));
            super::array_scope(linker, c);
            c.push(W::I64Const(0));
        }
        c.extend([W::StructNew(heap), if direct { W::Else } else { W::End }]);
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn as_direct<R: Read + Seek>(
    heap: u32,
    linker: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(heap, READ_ONLY, 0, c);
    c.push(W::If(BlockType::Result(PAYLOAD)));
    for read_only in [true, false] {
        let kind = if read_only {
            nio::Class::DirectByteBufferR
        } else {
            nio::Class::DirectByteBuffer
        };
        // The buffer starts at position zero and uses the segment's byte
        // offset relative to the allocation, never its absolute guest address.
        c.extend([W::I32Const(-1), W::I32Const(0)]);
        for slot in [SIZE, SIZE, 0, OFFSET] {
            field(heap, slot, 0, c);
        }
        c.push(W::I32Const(
            nio::DIRECT | nio::ATTACHED | if read_only { nio::READ_ONLY } else { 0 },
        ));
        field(heap, SCOPE, 0, c);
        field(heap, BASE, 0, c);
        c.extend([
            W::StructNew(linker.builtin_instance(Builtin::Nio(kind))),
            if read_only { W::Else } else { W::End },
        ]);
    }
}

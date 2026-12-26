//! A live DataBuffer over the image's packed i32 cells. Only int banks
//! already have Java's native array layout. Other banks retain their root
//! raster and translate individual reads and writes without copying pixels.
use super::*;
use crate::wasm::bytecode::documents::{cast, field, throw};

const CACHE: u32 = 12;
const PADDING: u32 = data_buffer::FIELDS.len() as u32;
const INT: ValType = ValType::I32;
const RASTER: Builtin = Builtin::Desktop(Raster);

pub(super) fn get<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ints = l.classes.load("[I")?;
    let matrix = l.classes.load("[[I")?;
    let bytes = l.classes.load("[B")?;
    let get = virtual_call(RASTER, "getDataBuffer", "()Ljava/awt/image/DataBuffer;", l)?;
    read(class, CACHE, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let mut init = Vec::new();
    read(class, PARENT, &mut init);
    init.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    read(class, KIND, &mut init);
    init.extend([
        W::LocalTee(1),
        W::I32Const(16),
        W::I32Sub,
        W::I32Const(storage::RGB16 - 16),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, l, &mut init);
    init.push(W::End);
    // Reordered layouts supplied by codecs have different physical offsets.
    read(class, model::MODEL, &mut init);
    init.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(
        l.builtin_instance(Builtin::Desktop(SampleModel)),
        model::CUSTOM,
        2,
        &mut init,
    );
    init.push(W::If(BlockType::Empty));
    throw(Builtin::UnsupportedOperationException, l, &mut init);
    init.extend([W::End, W::End]);

    by_kind(
        1,
        BlockType::Result(PAYLOAD),
        FORMATS.map(|f| {
            (
                f.transfer_type,
                f.elements,
                if f.view == BytePackedRaster {
                    f.bands[0].1
                } else {
                    0
                },
            )
        }),
        &mut init,
        |(ty, count, bits), c| {
            c.push(W::I32Const(ty));
            if bits != 0 {
                // Each packed row starts on a byte boundary.
                read(class, WIDTH, c);
                c.extend([
                    W::I32Const(bits.into()),
                    W::I32Mul,
                    W::I32Const(7),
                    W::I32Add,
                    W::I32Const(3),
                    W::I32ShrU,
                ]);
                read(class, HEIGHT, c);
                c.push(W::I32Mul);
            } else {
                read(class, PIXELS, c);
                c.extend([cast(ints), W::ArrayLen]);
                if ty == 1 && count >= 3 {
                    // Wide RGB(A) uses two internal words for each Java pixel.
                    c.extend([W::I32Const(1), W::I32ShrU]);
                }
                c.extend([W::I32Const(count), W::I32Mul]);
            }
            c.extend([W::I32Const(1), W::I32Const(1), W::ArrayNewDefault(ints)]);
            let buffer = match ty {
                3 => {
                    read(class, PIXELS, c);
                    c.extend([
                        cast(ints),
                        W::ArrayNewFixed {
                            array_type_index: matrix,
                            array_size: 1,
                        },
                    ]);
                    DataBufferInt
                }
                1 => {
                    c.push(W::LocalGet(0));
                    DataBufferUShort
                }
                _ => {
                    c.push(W::LocalGet(0));
                    DataBufferByte
                }
            };
            c.push(W::I32Const(0));
            if buffer == DataBufferByte {
                if bits != 0 {
                    read(class, HEIGHT, c);
                    c.push(W::ArrayNewDefault(bytes));
                } else {
                    c.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF));
                }
            }
            c.push(W::StructNew(l.builtin_instance(Builtin::Desktop(buffer))));
        },
    );
    init.push(W::Else);
    read(class, PARENT, &mut init);
    init.extend([W::Call(get), W::End]);
    write(class, CACHE, init, c);
    c.push(W::End);
    read(class, CACHE, c);
    Ok(vec![INT, PAYLOAD])
}

pub(in crate::wasm::bytecode::desktop) fn element<R: Read + Seek>(
    class: u32,
    owner: Class,
    index: u32,
    store: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let root = index + 1 + u32::from(store);
    let kind = root + 1;
    let pos = root + 2;
    let shift = root + 3;
    let raster = l.builtin_instance(RASTER);
    let ints = l.classes.load("[I")?;
    field(class, data_buffer::DATA, 0, c);
    c.extend([
        W::LocalTee(root),
        W::RefTestNonNull(HeapType::Concrete(raster)),
        W::If(BlockType::Empty),
        W::LocalGet(index),
    ]);
    field(class, data_buffer::SIZE, 0, c);
    c.extend([W::I32GeU, W::If(BlockType::Empty)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.push(W::End);
    field(raster, KIND, root, c);
    c.push(W::LocalSet(kind));
    let mask = if owner == DataBufferByte { 255 } else { 65535 };
    if owner == DataBufferByte {
        let bytes = l.classes.load("[B")?;
        for (format, bits) in [
            (palette::BINARY, 1),
            (palette::GRAY2, 2),
            (palette::GRAY4, 4),
        ] {
            c.extend([
                W::LocalGet(kind),
                W::I32Const(format),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            packed_row(class, raster, root, ints, bytes, index, bits, store, c);
            c.push(W::End);
        }
        // TYPE_3BYTE_BGR and TYPE_4BYTE_ABGR(_PRE) order their physical
        // bytes differently from the logical bands returned by getPixel.
        c.extend([
            W::LocalGet(kind),
            W::I32Const(BYTE_BGR),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(index),
            W::I32Const(3),
            W::I32DivU,
            W::LocalSet(pos),
            W::LocalGet(index),
            W::I32Const(3),
            W::I32RemU,
            W::I32Const(8),
            W::I32Mul,
            W::LocalSet(shift),
            W::Else,
            W::LocalGet(kind),
            W::I32Const(BYTE_ABGR),
            W::I32Sub,
            W::I32Const(1),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::LocalGet(index),
            W::I32Const(2),
            W::I32ShrU,
            W::LocalSet(pos),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(3),
            W::I32And,
            W::I32Const(8),
            W::I32Mul,
            W::LocalSet(shift),
            W::Else,
            W::LocalGet(index),
            W::LocalSet(pos),
            W::End,
            W::End,
        ]);
    } else {
        // Java exposes consecutive unsigned shorts. Skip the unused fourth
        // half-word after each RGB pixel, keeping RGBA contiguous.
        c.extend([
            W::LocalGet(index), W::LocalSet(pos),
            W::LocalGet(kind), W::I32Const(storage::RGB16), W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(kind), W::I32Const(storage::RGB16), W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(pos), W::LocalGet(pos), W::I32Const(3), W::I32DivU,
            W::I32Add, W::LocalSet(pos), W::End,
            W::LocalGet(pos), W::I32Const(1), W::I32And,
            W::I32Const(4), W::I32Shl, W::LocalSet(shift),
            W::LocalGet(pos), W::I32Const(1), W::I32ShrU, W::LocalSet(pos),
            W::End,
        ]);
    }
    if store {
        field(raster, PIXELS, root, c);
        c.extend([cast(ints), W::LocalGet(pos)]);
    }
    field(raster, PIXELS, root, c);
    c.extend([cast(ints), W::LocalGet(pos), W::ArrayGet(ints)]);
    if store {
        c.extend([
            W::I32Const(mask),
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Const(-1),
            W::I32Xor,
            W::I32And,
            W::LocalGet(index + 1),
            W::I32Const(mask),
            W::I32And,
            W::LocalGet(shift),
            W::I32Shl,
            W::I32Or,
            W::ArraySet(ints),
        ]);
    } else {
        c.extend([W::LocalGet(shift), W::I32ShrU, W::I32Const(mask), W::I32And]);
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

// Preserve the unused low bits of the last byte separately. They are
// observable through DataBuffer but must never spill into the next row.
fn packed_row(
    class: u32,
    raster: u32,
    root: u32,
    ints: u32,
    bytes: u32,
    index: u32,
    bits: i32,
    store: bool,
    c: &mut Vec<W<'static>>,
) {
    let stride = root + 2;
    let y = root + 3;
    let x = root + 4;
    let result = root + 5;
    let mask = (1 << bits) - 1;
    let n = 8 / bits;
    field(raster, WIDTH, root, c);
    c.extend([
        W::I32Const(n - 1),
        W::I32Add,
        W::I32Const(n),
        W::I32DivU,
        W::LocalSet(stride),
        W::LocalGet(index),
        W::LocalGet(stride),
        W::I32DivU,
        W::LocalSet(y),
        W::LocalGet(index),
        W::LocalGet(stride),
        W::I32RemU,
        W::I32Const(n),
        W::I32Mul,
        W::LocalSet(x),
    ]);
    for i in 0..n {
        let shift = 8 - (i + 1) * bits;
        c.push(W::LocalGet(x));
        field(raster, WIDTH, root, c);
        c.extend([W::I32GeU, W::If(BlockType::Empty)]);
        field(class, PADDING, 0, c);
        c.extend([cast(bytes), W::LocalGet(y)]);
        let spare = (1 << (shift + bits)) - 1;
        if store {
            c.extend([
                W::LocalGet(index + 1),
                W::I32Const(spare),
                W::I32And,
                W::ArraySet(bytes),
            ]);
        } else {
            c.extend([
                W::ArrayGetU(bytes),
                W::I32Const(spare),
                W::I32And,
                W::LocalGet(result),
                W::I32Or,
            ]);
        }
        c.extend([W::Return, W::End]);
        field(raster, PIXELS, root, c);
        c.extend([cast(ints), W::LocalGet(y)]);
        field(raster, WIDTH, root, c);
        c.extend([W::I32Mul, W::LocalGet(x), W::I32Add]);
        if store {
            c.extend([
                W::LocalGet(index + 1),
                W::I32Const(shift),
                W::I32ShrU,
                W::I32Const(mask),
                W::I32And,
                W::ArraySet(ints),
            ]);
        } else {
            c.extend([
                W::ArrayGet(ints),
                W::I32Const(mask),
                W::I32And,
                W::I32Const(shift),
                W::I32Shl,
                W::LocalGet(result),
                W::I32Or,
                W::LocalSet(result),
            ]);
        }
        c.extend([W::LocalGet(x), W::I32Const(1), W::I32Add, W::LocalSet(x)]);
    }
    if !store {
        c.push(W::LocalGet(result));
    }
    c.push(W::Return);
}

//! Construct the same color and sample models used by the public AWT APIs.
//! Each specifier describes one pixel until the caller requests a larger image.
use super::*;
use W::{Call, I32Const as I, LocalGet as G, LocalSet as S, LocalTee as T};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Banded,
    Interleaved,
    Packed,
    Grayscale(bool),
    Indexed,
}

fn reject<R: Read + Seek>(message: &str, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    b.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(message, l),
        b,
    );
    b.push(W::End);
}

pub(in crate::wasm::bytecode::desktop::image_io) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let cm = match op {
        Op::Banded | Op::Indexed => 6,
        Op::Interleaved => 5,
        Op::Packed => 7,
        Op::Grayscale(alpha) => 3 + u32::from(alpha),
    };
    let sm = cm + 1;
    let tmp = sm + 1;
    let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD];
    let new = |kind, desc: &str, slot, l: &mut Linker<R>, b: &mut Vec<W<'static>>| -> Result<_> {
        let (ty, init) = collections::constructor(class, Builtin::Desktop(kind), desc, l)?;
        b.extend([W::StructNewDefault(ty), T(slot)]);
        Ok(Call(init))
    };
    const COMPONENT: &str = "(Ljava/awt/color/ColorSpace;ZZII)V";
    const INTERLEAVED: &str = "(IIIII[I)V";
    match op {
        Op::Packed => {
            require(0, "colorSpace == null!", l, b);
            b.extend([
                G(0),
                Call(virtual_call(color_space::SPACE, "getType", "()I", l)?),
                I(5),
                W::I32Ne,
            ]);
            reject("colorSpace is not of type TYPE_RGB!", l, b);
            b.extend([G(5), I(3), W::I32GtU, G(5), I(2), W::I32Eq, W::I32Or]);
            reject("Bad value for transferType!", l, b);
            b.extend([
                G(1),
                G(2),
                W::I32Or,
                G(3),
                W::I32Or,
                G(4),
                W::I32Or,
                W::I32Eqz,
            ]);
            reject("No mask has at least 1 bit set!", l, b);
            let init = new(
                DirectColorModel,
                "(Ljava/awt/color/ColorSpace;IIIIIZI)V",
                cm,
                l,
                b,
            )?;
            b.extend([
                G(0),
                I(32),
                G(1),
                G(2),
                G(3),
                G(4),
                G(6),
                G(5),
                init,
                G(cm),
                I(1),
                I(1),
                Call(virtual_call(
                    MODEL,
                    "createCompatibleSampleModel",
                    "(II)Ljava/awt/image/SampleModel;",
                    l,
                )?),
                S(sm),
            ]);
        }
        Op::Banded | Op::Interleaved => {
            let ints = l.classes.load("[I")?;
            let banded = matches!(op, Op::Banded);
            let offsets = if banded { 2 } else { 1 };
            let data = offsets + 1;
            let alpha = data + 1;
            require(0, "colorSpace == null!", l, b);
            if banded {
                require(1, "bankIndices == null!", l, b);
            }
            require(offsets, "bandOffsets == null!", l, b);
            // Banded checks the transfer type before querying the color space.
            // Interleaved checks the number of bands first.
            let check_data_type = |l: &mut Linker<R>, b: &mut Vec<W<'static>>| {
                b.extend([G(data), I(5), W::I32GtU]);
                reject("Bad value for dataType!", l, b);
            };
            if banded {
                b.extend([
                    G(1),
                    cast(ints),
                    W::ArrayLen,
                    G(offsets),
                    cast(ints),
                    W::ArrayLen,
                    W::I32Ne,
                ]);
                reject("bankIndices.length != bandOffsets.length!", l, b);
                check_data_type(l, b);
            }
            b.extend([
                G(0),
                Call(virtual_call(
                    color_space::SPACE,
                    "getNumComponents",
                    "()I",
                    l,
                )?),
                G(alpha),
                W::I32Add,
                G(offsets),
                cast(ints),
                W::ArrayLen,
                W::I32Ne,
            ]);
            reject("bandOffsets.length is wrong!", l, b);
            if !banded {
                check_data_type(l, b);
            }
            let init = new(ComponentColorModel, COMPONENT, cm, l, b)?;
            b.extend([
                G(0),
                G(alpha),
                G(alpha + 1),
                I(3),
                I(1),
                G(alpha),
                W::Select,
                G(data),
                init,
            ]);
            if banded {
                let init = new(BandedSampleModel, "(IIII[I[I)V", sm, l, b)?;
                b.extend([G(data), I(1), I(1), I(1), G(1), G(offsets), init]);
            } else {
                // Gaps and reversed component order both contribute to pixel stride.
                let (lo, hi, i, x) = (tmp + 1, tmp + 2, tmp + 3, tmp + 4);
                locals.extend([ValType::I32; 4]);
                b.extend([
                    G(offsets),
                    cast(ints),
                    I(0),
                    W::ArrayGet(ints),
                    T(lo),
                    S(hi),
                    W::Loop(BlockType::Empty),
                    G(offsets),
                    cast(ints),
                    G(i),
                    W::ArrayGet(ints),
                    S(x),
                    G(x),
                    G(lo),
                    G(x),
                    G(lo),
                    W::I32LtS,
                    W::Select,
                    S(lo),
                    G(x),
                    G(hi),
                    G(x),
                    G(hi),
                    W::I32GtS,
                    W::Select,
                    S(hi),
                    G(i),
                    I(1),
                    W::I32Add,
                    T(i),
                    G(offsets),
                    cast(ints),
                    W::ArrayLen,
                    W::I32LtU,
                    W::BrIf(0),
                    W::End,
                ]);
                let init = new(PixelInterleavedSampleModel, INTERLEAVED, sm, l, b)?;
                b.extend([
                    G(data),
                    I(1),
                    I(1),
                    G(hi),
                    G(lo),
                    W::I32Sub,
                    I(1),
                    W::I32Add,
                    T(x),
                    G(x),
                    G(offsets),
                    init,
                ]);
            }
        }
        Op::Grayscale(_) | Op::Indexed => {
            let bytes = l.classes.load("[B")?;
            let ints = l.classes.load("[I")?;
            let (bits, data, max) = if matches!(op, Op::Indexed) {
                for c in 0..3 {
                    require(c, "LUT is null!", l, b);
                }
                (4, 5, 3)
            } else {
                (0, 1, 2)
            };
            let (len, i) = (tmp + 1, tmp + 2);
            locals.extend([ValType::I32; 2]);
            // A positive power of two no larger than sixteen.
            b.extend([
                G(bits),
                I(1),
                W::I32Sub,
                I(15),
                W::I32GtU,
                G(bits),
                G(bits),
                I(1),
                W::I32Sub,
                W::I32And,
                W::I32Or,
            ]);
            reject("Bad value for bits!", l, b);
            b.extend([G(data), I(max), W::I32GtU]);
            reject("Bad value for dataType!", l, b);
            b.extend([G(bits), I(8), W::I32GtU, G(data), W::I32Eqz, W::I32And]);
            reject("Too many bits for dataType!", l, b);
            b.extend([I(1), G(bits), W::I32Shl, S(len)]);
            if matches!(op, Op::Indexed) {
                for c in 0..4 {
                    if c == 3 {
                        b.extend([G(c), W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    }
                    b.extend([G(c), cast(bytes), W::ArrayLen, G(len), W::I32Ne]);
                    reject("LUT has improper length!", l, b);
                    if c == 3 {
                        b.push(W::End);
                    }
                }
                b.extend([G(3), W::RefIsNull, W::If(BlockType::Empty)]);
                let rgb = new(IndexColorModel, "(II[B[B[B)V", cm, l, b)?;
                b.extend([G(bits), G(len), G(0), G(1), G(2), rgb, W::Else]);
                let rgba = new(IndexColorModel, "(II[B[B[B[B)V", cm, l, b)?;
                b.extend([G(bits), G(len), G(0), G(1), G(2), G(3), rgba, W::End]);
            }
            b.extend([
                G(bits),
                I(8),
                W::I32Eq,
                G(data),
                W::I32Eqz,
                W::I32And,
                G(bits),
                I(16),
                W::I32Eq,
                G(data),
                I(1),
                W::I32Sub,
                I(2),
                W::I32LtU,
                W::I32And,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            let alpha = matches!(op, Op::Grayscale(true));
            if matches!(op, Op::Grayscale(_)) {
                let init = new(ComponentColorModel, COMPONENT, cm, l, b)?;
                b.extend([
                    I(color_space::GRAY),
                    Call(static_call(
                        class,
                        color_space::SPACE,
                        "getInstance",
                        color_space::LOOKUP,
                        l,
                    )?),
                    I(alpha as i32),
                    if alpha { G(3) } else { I(0) },
                    I(if alpha { 3 } else { 1 }),
                    G(data),
                    init,
                ]);
            }
            let init = new(PixelInterleavedSampleModel, INTERLEAVED, sm, l, b)?;
            let bands = if alpha { 2 } else { 1 };
            b.extend([G(data), I(1), I(1), I(bands), I(bands), I(0)]);
            if alpha {
                b.push(I(1));
            }
            b.extend([
                W::ArrayNewFixed {
                    array_type_index: ints,
                    array_size: bands as u32,
                },
                init,
                W::Else,
            ]);
            if matches!(op, Op::Grayscale(_)) {
                // Low-depth gray images use an evenly spaced opaque palette.
                b.extend([
                    G(len),
                    W::ArrayNewDefault(bytes),
                    S(tmp),
                    W::Loop(BlockType::Empty),
                    G(tmp),
                    cast(bytes),
                    G(i),
                    G(i),
                    I(255),
                    W::I32Mul,
                    G(len),
                    I(1),
                    W::I32Sub,
                    W::I32DivU,
                    W::ArraySet(bytes),
                    G(i),
                    I(1),
                    W::I32Add,
                    T(i),
                    G(len),
                    W::I32LtU,
                    W::BrIf(0),
                    W::End,
                ]);
                let init = new(IndexColorModel, "(II[B[B[B)V", cm, l, b)?;
                b.extend([G(bits), G(len), G(tmp), G(tmp), G(tmp), init]);
            }
            let init = new(MultiPixelPackedSampleModel, "(IIII)V", sm, l, b)?;
            b.extend([G(data), I(1), I(1), G(bits), init, W::End]);
        }
    }
    let init = new(
        ImageTypeSpecifier,
        "(Ljava/awt/image/ColorModel;Ljava/awt/image/SampleModel;)V",
        tmp,
        l,
        b,
    )?;
    b.extend([G(cm), G(sm), init, G(tmp)]);
    Ok(locals)
}

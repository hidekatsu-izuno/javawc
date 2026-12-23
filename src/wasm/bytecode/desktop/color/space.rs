//! Retain native components separately from the sRGB view used for drawing.
use super::*;
use crate::wasm::bytecode::{
    NIL,
    documents::{nonnull, throw},
};
use W::*;
const CS: Builtin = color_space::SPACE;
pub(super) const SPACE: u32 = 2;
pub(super) const NATIVE: u32 = 3;

pub(super) fn store(class: u32, field_index: u32) -> W<'static> {
    StructSet {
        struct_type_index: class,
        field_index,
    }
}
fn validate<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalTee(7),
        F32Const(0f32.into()),
        F32Lt,
        LocalGet(7),
        F32Const(1f32.into()),
        F32Gt,
        I32Or,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let arr = l.classes.load("[F")?;
    nonnull(1, l, c);
    nonnull(2, l, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(CS, "getNumComponents", "()I", l)?),
        LocalTee(4),
        LocalGet(2),
        cast(arr),
        ArrayLen,
        I32GtU,
        If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([End, LocalGet(3)]);
    validate(l, c);
    c.extend([
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(5),
        LocalGet(4),
        I32GeU,
        BrIf(1),
        LocalGet(2),
        cast(arr),
        LocalGet(5),
        ArrayGet(arr),
    ]);
    validate(l, c);
    c.extend([
        LocalGet(5),
        I32Const(1),
        I32Add,
        LocalSet(5),
        Br(0),
        End,
        End,
        LocalGet(0),
        cast(class),
        LocalGet(1),
        store(class, SPACE),
        LocalGet(0),
        cast(class),
        LocalGet(4),
        ArrayNewDefault(arr),
        LocalTee(6),
        store(class, NATIVE),
        LocalGet(6),
        cast(arr),
        I32Const(0),
        LocalGet(2),
        cast(arr),
        I32Const(0),
        LocalGet(4),
        ArrayCopy {
            array_type_index_dst: arr,
            array_type_index_src: arr,
        },
        LocalGet(1),
        LocalGet(6),
        Call(virtual_call(CS, "toRGB", FLOATS, l)?),
        LocalSet(6),
    ]);
    nonnull(6, l, c);
    c.extend([
        LocalGet(6),
        cast(arr),
        ArrayLen,
        I32Const(3),
        I32LtU,
        If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([End, LocalGet(0), cast(class)]);
    for i in 0..3 {
        c.extend([LocalGet(6), cast(arr), I32Const(i), ArrayGet(arr)]);
    }
    c.extend([
        ArrayNewFixed {
            array_type_index: arr,
            array_size: 3,
        },
        store(class, COMPONENTS),
        LocalGet(0),
        cast(class),
        LocalGet(3),
        store(class, ALPHA),
        LocalGet(0),
        cast(class),
        I32Const(0),
    ]);
    for (i, (shift, _)) in CHANNELS.iter().enumerate() {
        if i == 3 {
            c.push(LocalGet(3));
        } else {
            c.extend([LocalGet(6), cast(arr), I32Const(i as i32), ArrayGet(arr)]);
        }
        c.extend([
            F32Const(255f32.into()),
            F32Mul,
            I32TruncSatF32S,
            I32Const(*shift),
            I32Shl,
            I32Or,
        ]);
    }
    c.push(store(class, VALUE));
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, ValType::F32])
}

pub(super) fn components<R: Read + Seek>(
    class: u32,
    convert: bool,
    alpha: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let arr = l.classes.load("[F")?;
    let dest = if convert { 2 } else { 1 };
    let src = dest + 1;
    let n = dest + 2;
    if convert {
        nonnull(1, l, c);
        c.extend([
            LocalGet(1),
            LocalGet(0),
            Call(virtual_call(
                CLASS,
                "getColorSpace",
                "()Ljava/awt/color/ColorSpace;",
                l,
            )?),
            LocalGet(0),
            NIL,
            Call(virtual_call(CLASS, "getColorComponents", FLOATS, l)?),
            Call(virtual_call(CS, "toCIEXYZ", FLOATS, l)?),
            Call(virtual_call(CS, "fromCIEXYZ", FLOATS, l)?),
            LocalSet(src),
        ]);
        nonnull(src, l, c);
    } else {
        field(class, NATIVE, c);
        c.extend([
            LocalTee(src),
            RefIsNull,
            If(BlockType::Empty),
            LocalGet(0),
            LocalGet(1),
            Call(virtual_call(
                CLASS,
                if alpha {
                    "getRGBComponents"
                } else {
                    "getRGBColorComponents"
                },
                FLOATS,
                l,
            )?),
            Return,
            End,
        ]);
    }
    c.extend([
        LocalGet(src),
        cast(arr),
        ArrayLen,
        LocalSet(n),
        LocalGet(dest),
        RefIsNull,
        If(BlockType::Empty),
        LocalGet(n),
        I32Const(i32::from(alpha)),
        I32Add,
        ArrayNewDefault(arr),
        LocalSet(dest),
        End,
        LocalGet(dest),
        cast(arr),
        ArrayLen,
        LocalGet(n),
        I32Const(i32::from(alpha)),
        I32Add,
        I32LtU,
        If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([
        End,
        LocalGet(dest),
        cast(arr),
        I32Const(0),
        LocalGet(src),
        cast(arr),
        I32Const(0),
        LocalGet(n),
        ArrayCopy {
            array_type_index_dst: arr,
            array_type_index_src: arr,
        },
    ]);
    if alpha {
        c.extend([
            LocalGet(dest),
            cast(arr),
            LocalGet(n),
            LocalGet(0),
            NIL,
            Call(virtual_call(CLASS, "getRGBComponents", FLOATS, l)?),
            cast(arr),
            I32Const(3),
            ArrayGet(arr),
            ArraySet(arr),
        ]);
    }
    c.push(LocalGet(dest));
    Ok(vec![PAYLOAD, ValType::I32])
}

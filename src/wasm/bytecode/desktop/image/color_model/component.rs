//! Component models derive storage width from the transfer type. The
//! significant widths of unsigned samples may be smaller than storage.
use super::*;
use crate::wasm::bytecode::{
    collections,
    desktop::image_op::{begin, end},
    documents::{cast, nonnull, throw},
    link::NULL_REF,
};
use W::*;
type Code = Vec<W<'static>>;
const E: BlockType = BlockType::Empty;
const INT: ValType = ValType::I32;
const CM: Builtin = Builtin::Desktop(ColorModel);
const SM: Builtin = Builtin::Desktop(SampleModel);
const RASTER: Builtin = Builtin::Desktop(Raster);
pub(super) const CUSTOM: i32 = direct::CUSTOM + 1;
const FULL: &str = "(I[ILjava/awt/color/ColorSpace;ZZII)V";

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    explicit: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let alpha = if explicit { 3 } else { 2 };
    let pre = alpha + 1;
    let trans = alpha + 2;
    let ty = alpha + 3;
    let widths = ty + 1;
    let bits = ty + 2;
    let count = ty + 3;
    let i = ty + 4;
    let ints = l.classes.load("[I")?;
    c.extend([
        LocalGet(ty),
        Call(static_call(
            class,
            Builtin::Desktop(DataBuffer),
            "getDataTypeSize",
            "(I)I",
            l,
        )?),
        LocalSet(bits),
    ]);
    nonnull(1, l, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            color_space::SPACE,
            "getNumComponents",
            "()I",
            l,
        )?),
        LocalGet(alpha),
        I32Add,
        LocalSet(count),
    ]);
    if explicit {
        c.extend([
            LocalGet(ty),
            I32Const(1),
            I32LeU,
            LocalGet(ty),
            I32Const(3),
            I32Eq,
            I32Or,
            If(E),
            LocalGet(2),
            LocalSet(widths),
            End,
        ]);
    }
    c.extend([
        LocalGet(widths),
        RefIsNull,
        If(E),
        LocalGet(bits),
        LocalGet(count),
        ArrayNew(ints),
        LocalSet(widths),
        End,
    ]);
    let (_, init) = collections::constructor(class, CM, FULL, l)?;
    c.extend([
        LocalGet(0),
        LocalGet(bits),
        LocalGet(count),
        I32Mul,
        LocalGet(widths),
        LocalGet(1),
        LocalGet(alpha),
        LocalGet(pre),
        LocalGet(trans),
        LocalGet(ty),
        Call(init),
    ]);
    write(class, FORMAT, [I32Const(CUSTOM)], c);
    // Retain the packed image fast paths only for exact storage matches.
    c.extend([
        LocalGet(ty),
        I32Const(1),
        I32GtU,
        LocalGet(alpha),
        LocalGet(trans),
        I32Const(3),
        I32Ne,
        I32And,
        I32Or,
        If(E),
        Return,
        End,
    ]);
    begin(i, count, c);
    c.extend([
        LocalGet(widths),
        cast(ints),
        LocalGet(i),
        ArrayGet(ints),
        LocalGet(bits),
        I32Ne,
        If(E),
        Return,
        End,
    ]);
    end(i, c);
    for (id, plain, with_alpha) in [
        (1000, BYTE_BGR, BYTE_ABGR),
        (1003, gray::BYTE_GRAY, gray::GRAY_ALPHA8),
        (1004, storage::LINEAR8, storage::LINEAR8 + 1),
        (1001, storage::XYZ8, storage::XYZ_ALPHA8),
    ] {
        c.extend([
            LocalGet(1),
            I32Const(id),
            Call(static_call(
                class,
                color_space::SPACE,
                "getInstance",
                color_space::LOOKUP,
                l,
            )?),
            RefEq,
            If(E),
        ]);
        if id == 1003 {
            write(
                class,
                FORMAT,
                [
                    I32Const(with_alpha),
                    I32Const(plain),
                    LocalGet(alpha),
                    Select,
                    LocalGet(ty),
                    I32Add,
                ],
                c,
            );
        } else {
            c.extend([LocalGet(ty), If(E), Return, End]);
            write(
                class,
                FORMAT,
                [
                    I32Const(with_alpha),
                    I32Const(plain),
                    LocalGet(alpha),
                    Select,
                ],
                c,
            );
        }
        c.extend([LocalGet(pre), LocalGet(alpha), I32And, If(E)]);
        if id == 1000 {
            write(class, FORMAT, [I32Const(BYTE_ABGR_PRE)], c);
        } else {
            write(class, 7, [I32Const(1)], c);
        }
        c.extend([End, Return, End]);
    }
    Ok(vec![PAYLOAD, INT, INT, INT])
}

fn compatible<R: Read + Seek>(
    class: u32,
    writable: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    const N: u32 = 3;
    const MODEL: u32 = 4;
    const OFFSETS: u32 = 5;
    const I: u32 = 6;
    if writable {
        c.extend([LocalGet(0),LocalGet(1),LocalGet(2),Call(virtual_call(CM,"createCompatibleSampleModel","(II)Ljava/awt/image/SampleModel;",l)?),LocalTee(MODEL),LocalGet(MODEL),Call(virtual_call(SM,"createDataBuffer","()Ljava/awt/image/DataBuffer;",l)?),RefNull(NULL_REF),Call(static_call(class,RASTER,"createWritableRaster","(Ljava/awt/image/SampleModel;Ljava/awt/image/DataBuffer;Ljava/awt/Point;)Ljava/awt/image/WritableRaster;",l)?),Return]);
    } else {
        let ints = l.classes.load("[I")?;
        c.extend([
            LocalGet(0),
            Call(virtual_call(CM, "getNumComponents", "()I", l)?),
            LocalTee(N),
            ArrayNewDefault(ints),
            LocalSet(OFFSETS),
        ]);
        begin(I, N, c);
        c.extend([
            LocalGet(OFFSETS),
            cast(ints),
            LocalGet(I),
            LocalGet(I),
            ArraySet(ints),
        ]);
        end(I, c);
        read(class, base::TRANSFER, c);
        c.extend([I32Const(1), I32LeU, If(E)]);
        for owner in [PixelInterleavedSampleModel, ComponentSampleModel] {
            let (id, init) =
                collections::constructor(class, Builtin::Desktop(owner), "(IIIII[I)V", l)?;
            c.extend([StructNewDefault(id), LocalTee(MODEL)]);
            read(class, base::TRANSFER, c);
            c.extend([
                LocalGet(1),
                LocalGet(2),
                LocalGet(N),
                LocalGet(1),
                LocalGet(N),
                I32Mul,
                LocalGet(OFFSETS),
                Call(init),
                LocalGet(MODEL),
                Return,
            ]);
            if owner == PixelInterleavedSampleModel {
                c.push(End);
            }
        }
    }
    Ok(())
}

fn space<R: Read + Seek>(class: u32, id: i32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    read(class, base::SPACE, c);
    c.extend([
        I32Const(id),
        Call(static_call(
            class,
            color_space::SPACE,
            "getInstance",
            color_space::LOOKUP,
            l,
        )?),
        RefEq,
    ]);
    Ok(())
}
fn convert<R: Read + Seek>(
    class: u32,
    slot: u32,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    for (id, kind) in [(1004, storage::LINEAR8 + 1), (1001, storage::XYZ_ALPHA8)] {
        space(class, id, l, c)?;
        c.extend([
            If(E),
            LocalGet(slot),
            I32Const(kind),
            I32Const(i32::from(set)),
            Call(l.import(crate::wasm::archive_runtime::Import::ImageConvertPixel)),
            LocalSet(slot),
            End,
        ]);
    }
    Ok(())
}

pub(super) fn application_space<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) {
    color_space::fast_id(|code| read(class, base::SPACE, code), l, c);
    c.push(I32Eqz);
}

pub(super) fn check_result<R: Read + Seek>(
    slot: u32,
    floats: u32,
    count: W<'static>,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    nonnull(slot, l, c);
    c.extend([LocalGet(slot), cast(floats), ArrayLen, count, I32LtU, If(E)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.push(End);
}

pub(super) fn custom<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use Method::*;
    if !matches!(
        op,
        CreateCompatible(_)
            | Rgb(_)
            | Elements
            | Element
            | Convert(components::Op::Pack | components::Op::Scale(_) | components::Op::Unpack(_))
    ) {
        return Ok(());
    }
    read(class, FORMAT, c);
    c.extend([I32Const(CUSTOM), I32Eq, If(E)]);
    let floats = l.classes.load("[F")?;
    match op {
        CreateCompatible(writable) => compatible(class, writable, l, c)?,
        Rgb(true) => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefNull(NULL_REF),
                I32Const(0),
                Call(virtual_call(
                    CM,
                    "getNormalizedComponents",
                    "(Ljava/lang/Object;[FI)[F",
                    l,
                )?),
                LocalSet(1),
            ]);
            let channel = |index: W<'static>, max: f32, c: &mut Code| {
                c.extend([
                    LocalGet(1),
                    cast(floats),
                    index,
                    ArrayGet(floats),
                    F32Const(max.into()),
                    F32Mul,
                    F32Const(0.5f32.into()),
                    F32Add,
                    I32TruncSatF32S,
                ]);
            };
            c.extend([
                LocalGet(0),
                Call(virtual_call(CM, "getNumColorComponents", "()I", l)?),
                LocalSet(2),
                LocalGet(0),
                Call(virtual_call(CM, "hasAlpha", "()Z", l)?),
                If(BlockType::Result(INT)),
            ]);
            channel(LocalGet(2), 255.0, c);
            c.extend([
                I32Const(24),
                I32Shl,
                Else,
                I32Const(-0x1000000),
                End,
                LocalSet(3),
            ]);
            application_space(class, l, c);
            c.push(If(E));
            read(class, base::SPACE, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call(color_space::SPACE, "toRGB", "([F)[F", l)?),
                LocalSet(1),
            ]);
            check_result(1, floats, I32Const(3), l, c);
            c.extend([
                I32Const(3),
                LocalSet(2),
                End,
                LocalGet(2),
                I32Const(1),
                I32Eq,
                If(E),
            ]);
            channel(I32Const(0), 65535.0, c);
            c.extend([
                I32Const(gray::SHORT_GRAY),
                Call(static_call(
                    class,
                    gray::CONVERSIONS,
                    gray::READ,
                    CONVERT,
                    l,
                )?),
                I32Const(0xffffff),
                I32And,
                LocalGet(3),
                I32Or,
                Return,
                End,
                LocalGet(2),
                I32Const(3),
                I32Ne,
                If(E),
            ]);
            throw(Builtin::UnsupportedOperationException, l, c);
            c.push(End);
            for (i, shift) in [(0, 16), (1, 8), (2, 0)] {
                channel(I32Const(i), 255.0, c);
                c.extend([I32Const(shift), I32Shl, LocalGet(3), I32Or, LocalSet(3)]);
            }
            convert(class, 3, false, l, c)?;
            c.extend([LocalGet(3), Return]);
        }
        Rgb(false) => {
            c.extend([
                LocalGet(0),
                Call(virtual_call(CM, "getNumComponents", "()I", l)?),
                I32Const(1),
                I32Ne,
                If(E),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(End);
            for (ty, desc) in [(0, "[B"), (1, "[S"), (3, "[I")] {
                read(class, base::TRANSFER, c);
                c.extend([
                    I32Const(ty),
                    I32Eq,
                    If(E),
                    LocalGet(0),
                    LocalGet(1),
                    I32Const(1),
                    ArrayNew(l.classes.load(desc)?),
                    Call(virtual_call(CM, "getRGB", "(Ljava/lang/Object;)I", l)?),
                    Return,
                    End,
                ]);
            }
            throw(Builtin::IllegalArgumentException, l, c);
        }
        Elements => {
            convert(class, 1, true, l, c)?;
            let channel = |shift, c: &mut Code| {
                c.extend([
                    LocalGet(1),
                    I32Const(shift),
                    I32ShrU,
                    I32Const(255),
                    I32And,
                    F32ConvertI32S,
                    F32Const((1.0f32 / 255.0).into()),
                    F32Mul,
                ])
            };
            const RESULT: u32 = 8;
            const VALUES: u32 = 9;
            c.extend([
                LocalGet(0),
                LocalGet(0),
                Call(virtual_call(CM, "getNumColorComponents", "()I", l)?),
                LocalSet(3),
            ]);
            application_space(class, l, c);
            c.push(If(BlockType::Result(PAYLOAD)));
            // ComponentColorModel first computes linear gray with its own
            // luminance weights, then applies the destination ICC curve.
            read(class, base::SPACE, c);
            let icc = l.classes.load_builtin(Builtin::Desktop(IccColorSpace));
            c.extend([
                RefTestNonNull(HeapType::Concrete(icc)),
                LocalGet(3),
                I32Const(1),
                I32Eq,
                I32And,
                If(BlockType::Result(PAYLOAD)),
            ]);
            gray_profile(class, floats, l, c)?;
            c.push(Else);
            read(class, base::SPACE, c);
            for shift in [16, 8, 0] {
                channel(shift, c);
            }
            c.extend([
                ArrayNewFixed {
                    array_type_index: floats,
                    array_size: 3,
                },
                Call(virtual_call(color_space::SPACE, "fromRGB", "([F)[F", l)?),
                End,
                LocalSet(RESULT),
            ]);
            check_result(RESULT, floats, LocalGet(3), l, c);
            // Preserve callback-owned arrays even when alpha is present.
            c.extend([
                LocalGet(3),
                I32Const(1),
                I32Add,
                ArrayNewDefault(floats),
                LocalTee(VALUES),
                cast(floats),
                I32Const(0),
                LocalGet(RESULT),
                cast(floats),
                I32Const(0),
                LocalGet(3),
                ArrayCopy {
                    array_type_index_dst: floats,
                    array_type_index_src: floats,
                },
                LocalGet(VALUES),
                cast(floats),
                LocalGet(3),
            ]);
            channel(24, c);
            c.extend([
                ArraySet(floats),
                LocalGet(VALUES),
                Else,
                LocalGet(3),
                I32Const(1),
                I32Eq,
                If(BlockType::Result(PAYLOAD)),
                LocalGet(1),
                I32Const(gray::SHORT_GRAY),
                Call(static_call(
                    class,
                    gray::CONVERSIONS,
                    gray::STORE,
                    CONVERT,
                    l,
                )?),
                F32ConvertI32S,
                F32Const(65535f32.into()),
                F32Div,
            ]);
            channel(24, c);
            c.extend([
                ArrayNewFixed {
                    array_type_index: floats,
                    array_size: 2,
                },
                Else,
                LocalGet(3),
                I32Const(3),
                I32Ne,
                If(E),
            ]);
            throw(Builtin::UnsupportedOperationException, l, c);
            c.push(End);
            for shift in [16, 8, 0, 24] {
                channel(shift, c);
            }
            c.extend([
                ArrayNewFixed {
                    array_type_index: floats,
                    array_size: 4,
                },
                End,
                End,
                I32Const(0),
                LocalGet(2),
                Call(virtual_call(
                    CM,
                    "getDataElements",
                    "([FILjava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                Return,
            ]);
        }
        _ => {
            read(class, base::TRANSFER, c);
            c.extend([I32Const(2), I32Eq]);
            read(class, base::TRANSFER, c);
            c.extend([I32Const(4), I32GeU, I32Or, If(E)]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(End);
        }
    }
    c.push(End);
    Ok(())
}

fn gray_profile<R: Read + Seek>(
    class: u32,
    floats: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    // OpenJDK's byte model initializes the 8-bit LUT but dereferences the
    // absent 16-bit LUT when writing an int ARGB to noncanonical ICC gray.
    if l.classes.target_release() >= 21 {
        read(class, base::TRANSFER, c);
        c.extend([I32Eqz, If(E)]);
        throw(Builtin::NullPointerException, l, c);
        c.push(End);
    }
    read(class, base::SPACE, c);
    color_space::profile_data(l, c)?;
    c.extend([
        I32Const(color_space::GRAY),
        I32Const(color_space::GRAY),
        I32Const(1),
        LocalGet(1),
        I32Const(gray::SHORT_GRAY),
        Call(static_call(
            class,
            gray::CONVERSIONS,
            gray::STORE,
            CONVERT,
            l,
        )?),
        F32ConvertI32U,
        F32Const(65535f32.into()),
        F32Div,
        F32Const(0f32.into()),
        F32Const(0f32.into()),
        Call(l.import(crate::wasm::archive_runtime::Import::ImageIccColor)),
        I32Eqz,
        If(E),
    ]);
    throw(Builtin::Desktop(ProfileDataException), l, c);
    c.extend([
        End,
        Drop,
        Drop,
        ArrayNewFixed {
            array_type_index: floats,
            array_size: 1,
        },
    ]);
    Ok(())
}

//! Direct models share the built-in fast paths when masks and precision
//! match. Other layouts keep their immutable mask descriptor in the heap.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, nonnull, throw},
    link::NULL_REF,
};
use W::*;
type Code = Vec<W<'static>>;
const E: BlockType = BlockType::Empty;
const I: ValType = ValType::I32;
pub(in crate::wasm::bytecode::desktop::image) const CUSTOM: i32 = storage::GRAY_ALPHA_PRE16 + 1;
const PRE: u32 = 7;
pub(super) const DETAIL: u32 = 8;
// Four masks, pixel depth, transfer type, color space ID.
const BITS: i32 = 4;
const TRANSFER: i32 = 5;
const SPACE: i32 = 6;
const CM: Builtin = Builtin::Desktop(ColorModel);

const RANGE: Builtin = Builtin::ArrayIndexOutOfBoundsException;

fn reject<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    throw(error, l, c);
    c.push(End);
}
fn transfer_type(bits: u32, c: &mut Code) {
    c.extend([
        I32Const(0),
        I32Const(1),
        I32Const(3),
        LocalGet(bits),
        I32Const(16),
        I32LeS,
        Select,
        LocalGet(bits),
        I32Const(8),
        I32LeS,
        Select,
    ]);
}
pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    n: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Normalize all overloads to the local slots of the full constructor.
    if n != 8 {
        for i in (1..=n).rev() {
            c.extend([LocalGet(i), LocalSet(i + 1)]);
        }
        transfer_type(2, c);
        c.push(LocalSet(8));
        c.extend([I32Const(1000), LocalSet(9)]);
    } else {
        nonnull(1, l, c);
        c.extend([
            LocalGet(1),
            Call(virtual_call(color_space::SPACE, "getType", "()I", l)?),
            I32Const(5),
            I32Ne,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        // ID zero means that conversion belongs to the supplied ColorSpace.
        color_space::fast_id(|code| code.push(LocalGet(1)), l, c);
        c.extend([LocalTee(9), I32Eqz, If(E)]);
        for i in 0..3 {
            for (method, value) in [("getMinValue", 0.0f32), ("getMaxValue", 1.0f32)] {
                c.extend([
                    LocalGet(1),
                    I32Const(i),
                    Call(virtual_call(color_space::SPACE, method, "(I)F", l)?),
                    F32Const(value.into()),
                    F32Ne,
                    If(E),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    literal("Illegal min/max RGB component value", l),
                    c,
                );
                c.push(End);
            }
        }
        c.push(End);
        write(class, base::SPACE, [LocalGet(1)], c);
    }
    c.extend([
        LocalGet(2),
        I32Const(1),
        I32Sub,
        I32Const(31),
        I32GtU,
        LocalGet(3),
        LocalGet(4),
        I32Or,
        LocalGet(5),
        I32Or,
        LocalGet(6),
        I32Or,
        I32Eqz,
        I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
    for slot in 3..=6 {
        // A nonempty contiguous mask becomes 2^k - 1 after removing low zeros.
        c.extend([
            LocalGet(slot),
            LocalGet(slot),
            I32Ctz,
            I32ShrU,
            LocalTee(10),
            LocalGet(10),
            I32Const(1),
            I32Add,
            I32And,
            I32Const(32),
            LocalGet(slot),
            I32Clz,
            I32Sub,
            LocalGet(2),
            I32GtU,
            I32Or,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
    }
    c.extend([LocalGet(6), I32Eqz, If(E), I32Const(0), LocalSet(7), End]);
    write(class, base::PIXEL_BITS, [LocalGet(2)], c);
    write(class, base::TRANSFER, [LocalGet(8)], c);
    for (index, format) in FORMATS
        .iter()
        .enumerate()
        .filter(|(_, f)| f.class == DirectColorModel)
    {
        c.extend([LocalGet(9), I32Const(1000), I32Eq]);
        for (slot, value) in [
            (2, format.size),
            (7, i32::from(format.premultiplied)),
            (8, format.transfer),
        ]
        .into_iter()
        .chain((3..=6).zip(format.masks))
        {
            c.extend([LocalGet(slot), I32Const(value), I32Eq, I32And]);
        }
        c.push(If(E));
        write(class, FORMAT, [I32Const(index as i32 + 1)], c);
        c.extend([Return, End]);
    }
    write(class, FORMAT, [I32Const(CUSTOM)], c);
    write(class, PRE, [LocalGet(7)], c);
    write(
        class,
        DETAIL,
        [
            LocalGet(3),
            LocalGet(4),
            LocalGet(5),
            LocalGet(6),
            LocalGet(2),
            LocalGet(8),
            LocalGet(9),
            ArrayNewFixed {
                array_type_index: l.classes.load("[I")?,
                array_size: 7,
            },
        ],
        c,
    );
    Ok(vec![I; (10 - n) as usize])
}

#[derive(Clone, Copy)]
struct Layout {
    class: u32,
    ints: u32,
}
impl Layout {
    fn data(self, c: &mut Code) {
        read(self.class, DETAIL, c);
        c.push(cast(self.ints));
    }
    fn get(self, idx: i32, c: &mut Code) {
        self.data(c);
        c.extend([I32Const(idx), ArrayGet(self.ints)]);
    }
    fn count(self, c: &mut Code) {
        c.extend([I32Const(3), I32Const(4)]);
        self.get(3, c);
        c.extend([I32Eqz, Select]);
    }
    fn list(self, sizes: bool, c: &mut Code) {
        self.get(3, c);
        c.extend([If(BlockType::Result(PAYLOAD))]);
        for n in [4, 3] {
            for i in 0..n {
                self.get(i, c);
                if sizes {
                    c.push(I32Popcnt);
                }
            }
            c.push(ArrayNewFixed {
                array_type_index: self.ints,
                array_size: n as u32,
            });
            c.push(if n == 4 { Else } else { End });
        }
    }
}

pub(super) fn custom<R: Read + Seek>(
    op: Method,
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use Method::*;
    if !matches!(owner, ColorModel | PackedColorModel | DirectColorModel)
        || (owner == ColorModel && matches!(op, Element | Elements | CreateCompatible(_) | Rgb(_)))
        || !matches!(
            op,
            Size | Transfer
                | Alpha
                | Transparency
                | Components(_)
                | ComponentSizes(_)
                | Masks
                | Mask(_)
                | Space
                | Channel(24, _)
                | Rgb(_)
                | Elements
                | Element
                | CreateCompatible(_)
        )
    {
        return Ok(());
    }
    let class = l.classes.load_builtin(Builtin::Desktop(DirectColorModel));
    let d = Layout {
        class,
        ints: l.classes.load("[I")?,
    };
    read(
        l.classes.load_builtin(Builtin::Desktop(ColorModel)),
        FORMAT,
        c,
    );
    c.extend([I32Const(CUSTOM), I32Eq, If(E)]);
    match op {
        Size => d.get(BITS, c),
        Transfer => d.get(TRANSFER, c),
        Alpha => {
            d.get(3, c);
            c.extend([I32Eqz, I32Eqz]);
        }
        Transparency => {
            c.extend([I32Const(1), I32Const(2), I32Const(3)]);
            d.get(3, c);
            c.extend([I32Popcnt, I32Const(1), I32Eq, Select]);
            d.get(3, c);
            c.extend([I32Eqz, Select]);
        }
        Components(true) => c.push(I32Const(3)),
        Components(false) => d.count(c),
        ComponentSizes(false) | Masks => d.list(matches!(op, ComponentSizes(_)), c),
        Mask(Some(i)) => d.get(i as i32, c),
        ComponentSizes(true) | Mask(None) => {
            c.push(LocalGet(1));
            d.count(c);
            c.push(I32GeU);
            reject(RANGE, l, c);
            d.data(c);
            c.extend([LocalGet(1), ArrayGet(d.ints)]);
            if matches!(op, ComponentSizes(_)) {
                c.push(I32Popcnt);
            }
        }
        Space => {
            read(class, base::SPACE, c);
            c.extend([RefIsNull, I32Eqz, If(E)]);
            read(class, base::SPACE, c);
            c.extend([Return, End]);
            d.get(SPACE, c);
            c.push(Call(static_call(
                class,
                color_space::SPACE,
                "getInstance",
                color_space::LOOKUP,
                l,
            )?));
        }
        CreateCompatible(writable) => {
            if writable {
                d.get(BITS, c);
                c.push(LocalSet(3));
                transfer_type(3, c);
                c.extend([LocalGet(1), LocalGet(2)]);
                d.list(false, c);
                c.extend([
                    RefNull(NULL_REF),
                    Call(static_call(
                        class,
                        Builtin::Desktop(Raster),
                        "createPackedRaster",
                        "(III[ILjava/awt/Point;)Ljava/awt/image/WritableRaster;",
                        l,
                    )?),
                ]);
            } else {
                let (id, init) = collections::constructor(
                    class,
                    Builtin::Desktop(SinglePixelPackedSampleModel),
                    "(III[I)V",
                    l,
                )?;
                c.extend([StructNewDefault(id), LocalTee(4)]);
                d.get(TRANSFER, c);
                c.extend([LocalGet(1), LocalGet(2)]);
                d.list(false, c);
                c.extend([Call(init), LocalGet(4)]);
            }
        }
        Element => {
            nonnull(1, l, c);
            c.push(I32Const(0));
            for i in 0..4 {
                if i == 3 {
                    c.push(LocalSet(4));
                    d.get(3, c);
                    c.extend([I32Eqz, If(E), LocalGet(4), Return, End, LocalGet(4)]);
                }
                c.extend([
                    LocalGet(2),
                    I32Const(i),
                    I32Add,
                    LocalTee(3),
                    LocalGet(1),
                    cast(d.ints),
                    ArrayLen,
                    I32GeU,
                ]);
                reject(RANGE, l, c);
                c.extend([LocalGet(1), cast(d.ints), LocalGet(3), ArrayGet(d.ints)]);
                d.get(i, c);
                c.extend([I32Ctz, I32Shl]);
                d.get(i, c);
                c.extend([I32And, I32Or]);
            }
        }
        Channel(24, object) => {
            // Alpha is independent of color conversion, including when a
            // user-defined toRGB throws or has observable side effects.
            d.get(3, c);
            c.extend([
                I32Eqz,
                If(E),
                I32Const(255),
                Return,
                End,
                LocalGet(0),
                LocalGet(1),
                RefNull(NULL_REF),
                I32Const(0),
                Call(virtual_call(
                    CM,
                    "getComponents",
                    if object {
                        "(Ljava/lang/Object;[II)[I"
                    } else {
                        "(I[II)[I"
                    },
                    l,
                )?),
                cast(d.ints),
                I32Const(3),
                ArrayGet(d.ints),
                F32ConvertI32U,
                F32Const(255.0f32.into()),
            ]);
            d.get(3, c);
            d.get(3, c);
            c.extend([
                I32Ctz,
                I32ShrU,
                F32ConvertI32U,
                F32Div,
                F32Mul,
                F32Const(0.5f32.into()),
                F32Add,
                I32TruncSatF32S,
            ]);
        }
        Rgb(obj) => decode(d, obj, l, c)?,
        Elements => encode(d, l, c)?,
        _ => unreachable!(),
    }
    c.extend([Return, End]);
    Ok(())
}

fn linear<R: Read + Seek>(d: Layout, slot: u32, encode: bool, l: &mut Linker<R>, c: &mut Code) {
    d.get(SPACE, c);
    c.extend([
        I32Const(1004),
        I32Eq,
        If(E),
        LocalGet(slot),
        I32Const(storage::LINEAR8 + 1),
        I32Const(i32::from(encode)),
        Call(l.import(crate::wasm::archive_runtime::Import::ImageConvertPixel)),
        LocalSet(slot),
        End,
    ]);
}

fn decode<R: Read + Seek>(d: Layout, object: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    const RAW: u32 = 2;
    const RESULT: u32 = 3;
    const MASK: u32 = 4;
    if object {
        nonnull(1, l, c);
        for (ty, desc) in [(0, "[B"), (1, "[S"), (3, "[I")] {
            let array = l.classes.load(desc)?;
            d.get(TRANSFER, c);
            c.extend([I32Const(ty), I32Eq, If(E), LocalGet(1)]);
            l.checked_cast(array, 1, c);
            c.extend([cast(array), ArrayLen, I32Eqz]);
            reject(RANGE, l, c);
            c.extend([
                LocalGet(1),
                cast(array),
                I32Const(0),
                if ty == 3 {
                    ArrayGet(array)
                } else {
                    ArrayGetU(array)
                },
                LocalSet(RAW),
                End,
            ]);
        }
    } else {
        c.extend([LocalGet(1), LocalSet(RAW)]);
    }
    // Normalize the packed samples before invoking toRGB, preserving
    // precision for masks wider than eight bits.
    let rgb = if object { 7 } else { 5 };
    let floats = l.classes.load("[F")?;
    d.get(SPACE, c);
    c.extend([I32Eqz, If(E)]);
    read(d.class, base::SPACE, c);
    c.extend([
        LocalGet(0),
        LocalGet(0),
        LocalGet(RAW),
        RefNull(NULL_REF),
        I32Const(0),
        Call(virtual_call(CM, "getComponents", "(I[II)[I", l)?),
        I32Const(0),
        RefNull(NULL_REF),
        I32Const(0),
        Call(virtual_call(
            CM,
            "getNormalizedComponents",
            "([II[FI)[F",
            l,
        )?),
        Call(virtual_call(color_space::SPACE, "toRGB", "([F)[F", l)?),
        LocalSet(rgb),
    ]);
    component::check_result(rgb, floats, I32Const(3), l, c);
    c.extend([
        LocalGet(0),
        LocalGet(RAW),
        Call(virtual_call(CM, "getAlpha", "(I)I", l)?),
        I32Const(24),
        I32Shl,
    ]);
    for (index, shift) in [(0, 16), (1, 8), (2, 0)] {
        c.extend([
            LocalGet(rgb),
            cast(floats),
            I32Const(index),
            ArrayGet(floats),
            F32Const(255.0f32.into()),
            F32Mul,
            F32Const(0.5f32.into()),
            F32Add,
            I32TruncSatF32S,
            I32Const(shift),
            I32Shl,
            I32Or,
        ]);
    }
    c.extend([Return, End]);
    c.extend([I32Const(0), LocalSet(RESULT)]);
    let sample = |c: &mut Code| {
        c.extend([
            LocalGet(RAW),
            LocalGet(MASK),
            I32And,
            LocalGet(MASK),
            I32Ctz,
            I32ShrU,
            F32ConvertI32U,
            F32Const(255.0f32.into()),
            LocalGet(MASK),
            LocalGet(MASK),
            I32Ctz,
            I32ShrU,
            F32ConvertI32U,
            F32Div,
            F32Mul,
        ]);
    };
    for (i, shift) in [(3, 24), (0, 16), (1, 8), (2, 0)] {
        d.get(i, c);
        c.extend([LocalTee(MASK), If(E)]);
        if i == 3 {
            sample(c);
        } else {
            read(d.class, PRE, c);
            c.push(If(BlockType::Result(ValType::F32)));
            sample(c);
            c.push(F32Const(255.0f32.into()));
            c.push(F32Mul);
            d.get(3, c);
            c.push(LocalSet(MASK));
            sample(c);
            c.extend([F32Div, Else]);
            sample(c);
            c.push(End);
        }
        c.extend([
            F32Const(0.5f32.into()),
            F32Add,
            I32TruncSatF32S,
            I32Const(shift),
            I32Shl,
            LocalGet(RESULT),
            I32Or,
            LocalSet(RESULT),
        ]);
        if i == 3 {
            c.extend([LocalGet(RAW), LocalGet(MASK), I32And, I32Eqz]);
            read(d.class, PRE, c);
            c.extend([
                I32And,
                If(E),
                I32Const(0),
                Return,
                End,
                Else,
                I32Const(-0x1000000),
                LocalSet(RESULT),
            ]);
        }
        c.push(End);
    }
    linear(d, RESULT, false, l, c);
    c.push(LocalGet(RESULT));
    Ok(())
}

fn encode<R: Read + Seek>(d: Layout, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    const MASK: u32 = 3;
    const RAW: u32 = 4;
    const VALUES: u32 = 8;
    let floats = l.classes.load("[F")?;
    d.get(SPACE, c);
    c.extend([I32Eqz, If(E)]);
    read(d.class, base::SPACE, c);
    for shift in [16, 8, 0] {
        c.extend([
            LocalGet(1),
            I32Const(shift),
            I32ShrU,
            I32Const(255),
            I32And,
            F32ConvertI32U,
            F32Const((1.0f32 / 255.0).into()),
            F32Mul,
        ]);
    }
    c.extend([
        ArrayNewFixed {
            array_type_index: floats,
            array_size: 3,
        },
        Call(virtual_call(color_space::SPACE, "fromRGB", "([F)[F", l)?),
        LocalSet(VALUES),
    ]);
    component::check_result(VALUES, floats, I32Const(3), l, c);
    c.push(End);
    linear(d, 1, true, l, c);
    c.extend([I32Const(0), LocalSet(RAW)]);
    for (i, shift) in [(0, 16), (1, 8), (2, 0), (3, 24)] {
        d.get(i, c);
        c.extend([LocalTee(MASK), If(E)]);
        if i != 3 {
            c.extend([
                LocalGet(VALUES),
                RefIsNull,
                If(BlockType::Result(ValType::F32)),
            ]);
        }
        c.extend([
            LocalGet(1),
            I32Const(shift),
            I32ShrU,
            I32Const(255),
            I32And,
            F32ConvertI32U,
            F32Const((1.0f32 / 255.0).into()),
            F32Mul,
        ]);
        if i != 3 {
            c.extend([
                Else,
                LocalGet(VALUES),
                cast(floats),
                I32Const(i),
                ArrayGet(floats),
                End,
            ]);
            read(d.class, PRE, c);
            c.extend([
                If(BlockType::Result(ValType::F32)),
                LocalGet(1),
                I32Const(24),
                I32ShrU,
                F32ConvertI32U,
                F32Const((1.0f32 / 255.0).into()),
                F32Mul,
                Else,
                F32Const(1.0f32.into()),
                End,
                F32Mul,
            ]);
        }
        c.extend([
            LocalGet(MASK),
            LocalGet(MASK),
            I32Ctz,
            I32ShrU,
            F32ConvertI32U,
            F32Mul,
            F32Const(0.5f32.into()),
            F32Add,
            I32TruncSatF32U,
            LocalGet(MASK),
            I32Ctz,
            I32Shl,
            LocalGet(RAW),
            I32Or,
            LocalSet(RAW),
            End,
        ]);
    }
    for (ty, desc) in [(0, "[B"), (1, "[S"), (3, "[I")] {
        let array = l.classes.load(desc)?;
        d.get(TRANSFER, c);
        c.extend([
            I32Const(ty),
            I32Eq,
            If(E),
            LocalGet(2),
            RefIsNull,
            If(E),
            I32Const(1),
            ArrayNewDefault(array),
            LocalSet(2),
            End,
            LocalGet(2),
        ]);
        l.checked_cast(array, 2, c);
        c.extend([cast(array), ArrayLen, I32Eqz]);
        reject(RANGE, l, c);
        c.extend([
            LocalGet(2),
            cast(array),
            I32Const(0),
            LocalGet(RAW),
            ArraySet(array),
            LocalGet(2),
            Return,
            End,
        ]);
    }
    throw(Builtin::UnsupportedOperationException, l, c);
    Ok(())
}

//! Mode zero uses fast source-over. Positive composite modes pack rule, extra
//! alpha and coverage. Negative modes carry the bitwise XOR color.
use super::*;
use crate::wasm::bytecode::documents::{cast, field, throw};
use W::*;

pub(super) fn default_composite<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.classes.load_builtin(alpha::CLASS);
    c.extend([
        Call(l.initialize(ty)),
        GlobalGet(l.object_constant(alpha::CLASS, "SrcOver").index),
    ]);
}

pub(super) fn xor<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(1), RefIsNull, If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal("null XORColor", l),
        c,
    );
    c.push(End);
    let rgb = virtual_call(color::CLASS, "getRGB", "()I", l)?;
    let ty = l.builtin_instance(Builtin::Desktop(XorComposite));
    // Negative modes carry a bitwise XOR color in the low 24 bits.
    set(
        class,
        MODE,
        [
            LocalGet(1),
            Call(rgb),
            I32Const(0xffffff),
            I32And,
            I32Const(i32::MIN),
            I32Or,
        ],
        c,
    );
    c.extend([LocalGet(0), cast(class)]);
    get(class, MODE, c);
    c.extend([
        StructNew(ty),
        StructSet {
            struct_type_index: class,
            field_index: COMPOSITE,
        },
    ]);
    Ok(())
}

pub(super) fn install<R: Read + Seek>(
    class: u32,
    reset: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if reset {
        c.extend([LocalGet(0), cast(class)]);
        default_composite(l, c);
        c.push(StructSet {
            struct_type_index: class,
            field_index: COMPOSITE,
        });
        set(class, MODE, [I32Const(0)], c);
        return;
    }
    let ty = l.classes.load_builtin(alpha::CLASS);
    c.extend([LocalGet(1), RefIsNull, If(BlockType::Empty)]);
    throw(Builtin::IllegalArgumentException, l, c);
    let xor = l.classes.load_builtin(Builtin::Desktop(XorComposite));
    c.extend([
        End,
        LocalGet(1),
        RefTestNonNull(HeapType::Concrete(xor)),
        If(BlockType::Empty),
    ]);
    set(class, COMPOSITE, [LocalGet(1)], c);
    c.extend([LocalGet(0), cast(class)]);
    field(xor, 0, 1, c);
    c.extend([
        StructSet {
            struct_type_index: class,
            field_index: MODE,
        },
        Return,
    ]);
    c.extend([
        End,
        LocalGet(1),
        RefTestNonNull(HeapType::Concrete(ty)),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.push(End);
    set(class, COMPOSITE, [LocalGet(1)], c);
    c.extend([LocalGet(0), cast(class), LocalGet(1)]);
    default_composite(l, c);
    c.extend([
        RefEq,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
    ]);
    field(ty, 0, 1, c);
    c.extend([I32Const(16), I32Shl]);
    field(ty, 1, 1, c);
    c.extend([
        F32Const(255f32.into()),
        F32Mul,
        F32Const(0.5f32.into()),
        F32Add,
        I32TruncF32S,
        I32Const(8),
        I32Shl,
        I32Or,
        End,
        StructSet {
            struct_type_index: class,
            field_index: MODE,
        },
    ]);
}

pub(super) fn span_mode(class: u32, coverage: Option<u32>, blit: bool, c: &mut Vec<W<'static>>) {
    get(class, MODE, c);
    c.extend([I32Const(0), I32LtS, If(BlockType::Result(ValType::I32))]);
    get(class, MODE, c);
    if blit {
        c.extend([I32Const(alpha::XOR_IMAGE), I32Or]);
    }
    c.push(Else);
    get(class, MODE, c);
    c.push(coverage.map(LocalGet).unwrap_or(I32Const(255)));
    c.push(I32Or);
    if !blit {
        c.extend([I32Const(image::SOLID_FLAG), I32Const(0)]);
        get(class, PATTERN, c);
        c.extend([RefIsNull, Select, I32Or]);
    }
    c.push(I32Const(if blit && coverage.is_some() {
        image::BLIT
    } else {
        0
    }));
    get(class, MODE, c);
    c.extend([Select, End]);
}

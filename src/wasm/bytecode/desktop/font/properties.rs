//! Font identity, derivation and Java text attributes.
use super::*;
use crate::wasm::bytecode::{NIL, boxing::Primitive, collections, text};
use W::*;

const FACE: Builtin = Builtin::Desktop(Font);
const KEY: Builtin = Builtin::Text(text::Class::TextAttribute);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const HASH: Builtin = Builtin::Collections(collections::Class::HashMap);
pub(super) const ATTRS: &[&str] = &[
    "FAMILY",
    "WEIGHT",
    "WIDTH",
    "POSTURE",
    "SIZE",
    "TRANSFORM",
    "SUPERSCRIPT",
    "CHAR_REPLACEMENT",
    "FOREGROUND",
    "BACKGROUND",
    "UNDERLINE",
    "STRIKETHROUGH",
    "RUN_DIRECTION",
    "BIDI_EMBEDDING",
    "JUSTIFICATION",
    "INPUT_METHOD_HIGHLIGHT",
    "INPUT_METHOD_UNDERLINE",
    "SWAP_COLORS",
    "NUMERIC_SHAPING",
    "KERNING",
    "LIGATURES",
    "TRACKING",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Describe(i32, bool),
    Decode,
    Property(bool),
    Copy,
    Derive(bool, bool, bool),
    Transform(bool),
    Equals,
    Hash,
    FromMap(bool, bool),
    Attributes(bool),
    Layout,
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Decode | Self::Property(_) | Self::FromMap(true, _) => PUBLIC | STATIC,
            Self::Copy => PROTECTED,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Describe(op, locale) => {
                if locale {
                    nonnull(1, l, c);
                }
                handle(class, 3, c);
                field(class, 0, 0, c);
                let chars = l.classes.load("[C")?;
                c.extend(standard::backing(l.runtime_string(), chars));
                for slot in [1, 4, 7] {
                    field(class, slot, 0, c);
                }
                c.extend([
                    I32Const(op),
                    Call(l.import(Import::FontDescribe)),
                    cast(chars),
                    StructNew(l.runtime_string()),
                ]);
            }
            Self::Property(fallback) => {
                let prop = static_call(
                    class,
                    Builtin::System,
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?;
                c.extend([
                    LocalGet(0),
                    Call(prop),
                    LocalTee(0),
                    RefIsNull,
                    If(BlockType::Empty),
                    if fallback { LocalGet(1) } else { NIL },
                    Return,
                    End,
                    LocalGet(0),
                    Call(static_call(
                        class,
                        FACE,
                        "decode",
                        "(Ljava/lang/String;)Ljava/awt/Font;",
                        l,
                    )?),
                ]);
            }
            Self::Decode => {
                let (ty, init) =
                    collections::constructor(class, FACE, "(Ljava/lang/String;II)V", l)?;
                let chars = l.classes.load("[C")?;
                c.extend([
                    LocalGet(0),
                    RefIsNull,
                    If(BlockType::Empty),
                    literal("Dialog", l),
                    LocalSet(0),
                    End,
                    StructNewDefault(ty),
                    LocalTee(1),
                ]);
                c.extend(standard::text(0, l.runtime_string(), chars));
                c.extend([
                    Call(l.import(Import::FontDecode)),
                    LocalSet(3),
                    LocalSet(2),
                    cast(chars),
                    StructNew(l.runtime_string()),
                    LocalGet(2),
                    LocalGet(3),
                    Call(init),
                    LocalGet(1),
                ]);
                locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
            }
            Self::Copy => {
                nonnull(1, l, c);
                for i in 0..FONT.len() as u32 {
                    c.extend([LocalGet(0), cast(class)]);
                    field(class, i, 1, c);
                    set(class, i, c);
                }
            }
            Self::Derive(style, size, tx) => {
                let arg = 1 + u32::from(style);
                let name = arg + u32::from(tx || size);
                let points = name + 1;
                locals.extend([PAYLOAD, ValType::F32]);
                if tx {
                    materialize(class, 0, c);
                    c.extend([LocalGet(arg), RefIsNull]);
                    fail(Builtin::IllegalArgumentException, l, c);
                }
                if style {
                    // applyStyle reads the two low bits. The plain constructor
                    // instead rejects a style with any other bit set.
                    field(class, HAS_VALUES, 0, c);
                    c.extend([
                        If(BlockType::Result(ValType::I32)),
                        LocalGet(1),
                        I32Const(3),
                        I32And,
                        Else,
                        LocalGet(1),
                        I32Const(0),
                        LocalGet(1),
                        I32Const(3),
                        I32LeU,
                        Select,
                        End,
                        LocalSet(1),
                    ]);
                }
                if size {
                    c.push(LocalGet(arg));
                } else if style && !tx {
                    // The simple deriveFont(int) overload uses the rounded size.
                    field(class, HAS_VALUES, 0, c);
                    c.push(If(BlockType::Result(ValType::F32)));
                    field(class, 2, 0, c);
                    c.push(Else);
                    field(class, 4, 0, c);
                    c.extend([F32ConvertI32S, End]);
                } else {
                    field(class, 2, 0, c);
                }
                c.push(LocalSet(points));
                normalize_size(class, 0, points, c);
                field(class, 0, 0, c);
                c.push(LocalSet(name));
                normalize_family(class, 0, name, l, c)?;
                c.push(LocalGet(name));
                if style {
                    c.push(LocalGet(1));
                } else {
                    field(class, 1, 0, c);
                }
                c.push(LocalGet(points));
                if style {
                    field(class, 7, 0, c);
                    c.push(If(BlockType::Result(EXT)));
                    field(class, 3, 0, c);
                    c.push(Else);
                    c.extend(standard::text(
                        name,
                        l.runtime_string(),
                        l.classes.load("[C")?,
                    ));
                    c.extend([LocalGet(1), Call(l.import(Import::FontOpen)), End]);
                } else {
                    field(class, 3, 0, c);
                }
                rounded_size(points, c);
                if tx {
                    c.extend([
                        LocalGet(arg),
                        Call(virtual_call(TX, "isIdentity", "()Z", l)?),
                        If(BlockType::Result(PAYLOAD)),
                        NIL,
                        Else,
                    ]);
                    copy_transform(arg, l, c);
                    c.push(End);
                } else {
                    field(class, 5, 0, c);
                }
                field(class, 6, 0, c);
                field(class, 7, 0, c);
                for slot in [WEIGHT, POSTURE] {
                    if style {
                        c.push(F32Const(0f32.into()));
                    } else {
                        field(class, slot, 0, c);
                    }
                }
                field(class, SECONDARY, 0, c);
                field(class, HAS_VALUES, 0, c);
                c.push(StructNew(l.builtin_instance(FACE)));
            }
            Self::Transform(false) => return transform(class, l, c),
            Self::Transform(true) => attribute_flag(class, 0, true, l, c)?,
            Self::Hash => {
                field(class, 0, 0, c);
                c.push(Call(virtual_call(Builtin::String, "hashCode", "()I", l)?));
                for i in [1, 4] {
                    field(class, i, 0, c);
                    c.push(I32Xor);
                }
                field(class, 5, 0, c);
                c.extend([RefIsNull, I32Eqz, If(BlockType::Result(ValType::I32))]);
                field(class, 5, 0, c);
                c.extend([
                    Call(virtual_call(TX, "hashCode", "()I", l)?),
                    Else,
                    I32Const(0),
                    End,
                    I32Xor,
                ]);
            }
            Self::Equals => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    RefEq,
                    If(BlockType::Empty),
                    I32Const(1),
                    Return,
                    End,
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for i in 0..3 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.push(match i {
                        0 => Call(virtual_call(
                            Builtin::String,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?),
                        1 => I32Eq,
                        _ => F32Eq,
                    });
                    if i > 0 {
                        c.push(I32And);
                    }
                }
                field(class, 4, 0, c);
                field(class, 4, 1, c);
                c.extend([
                    I32Eq,
                    I32And,
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for transformed in [true, false] {
                    attribute_flag(class, 0, transformed, l, c)?;
                    attribute_flag(class, 1, transformed, l, c)?;
                    c.extend([I32Ne, If(BlockType::Empty), I32Const(0), Return, End]);
                }
                field(class, HAS_VALUES, 0, c);
                field(class, HAS_VALUES, 1, c);
                c.extend([
                    I32Or,
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(1),
                    Return,
                    End,
                ]);
                materialize(class, 0, c);
                materialize(class, 1, c);
                field(class, SECONDARY, 0, c);
                field(class, SECONDARY, 1, c);
                c.push(I32Eq);
                for slot in [WEIGHT, POSTURE] {
                    field(class, slot, 0, c);
                    field(class, slot, 1, c);
                    c.extend([F32Eq, I32And]);
                }
                let equals = static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?;
                // Compare the requested transform separately from width and
                // superscript, even when the composed matrices coincide.
                for slot in [5, 6] {
                    field(class, slot, 0, c);
                    field(class, slot, 1, c);
                    c.extend([Call(equals), I32And]);
                }
            }
            Self::FromMap(factory, derive) => return from_map(class, factory, derive, l, c),
            Self::Attributes(keys) => return attributes(class, keys, l, c),
            Self::Layout => attribute_flag(class, 0, false, l, c)?,
        }
        Ok(locals)
    }
}
pub(super) fn key<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(GlobalGet(l.object_constant(KEY, name).index));
}
pub(super) fn init_keys<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.classes.load_builtin(KEY);
    c.push(Call(l.initialize(ty)));
}
pub(in crate::wasm::bytecode::desktop) fn features<R: Read + Seek>(
    font: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::archive_runtime::font_features::*;
    let class = l.classes.load_builtin(FACE);
    let int = l.classes.load_builtin(Builtin::Wrapper(Primitive::Int));
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let result = BlockType::Result(ValType::I32);
    field(class, 6, font, c);
    c.extend([RefIsNull, If(result), I32Const(0), Else]);
    init_keys(l, c);
    for (name, bit) in [("KERNING", KERNING), ("LIGATURES", LIGATURES)] {
        field(class, 6, font, c);
        key(name, l, c);
        c.extend([
            Call(get),
            LocalTee(tmp),
            RefTestNonNull(HeapType::Concrete(int)),
            If(result),
            I32Const(bit),
            I32Const(0),
        ]);
        field(int, 0, tmp, c);
        c.extend([I32Const(1), I32Eq, Select, Else, I32Const(0), End]);
    }
    c.push(I32Or);
    let boolean = l.classes.load_builtin(Builtin::Wrapper(Primitive::Boolean));
    field(class, 6, font, c);
    key("FOREGROUND", l, c);
    c.extend([
        Call(get),
        RefIsNull,
        I32Eqz,
        I32Const(HAS_FOREGROUND),
        I32Mul,
        I32Or,
    ]);
    field(class, 6, font, c);
    key("BACKGROUND", l, c);
    c.extend([Call(get), RefIsNull, I32Eqz]);
    field(class, 6, font, c);
    key("SWAP_COLORS", l, c);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefTestNonNull(HeapType::Concrete(boolean)),
        If(result),
    ]);
    field(boolean, 0, tmp, c);
    c.extend([
        Else,
        I32Const(0),
        End,
        I32Or,
        I32Const(HAS_BACKGROUND),
        I32Mul,
        I32Or,
    ]);
    field(class, 6, font, c);
    key("STRIKETHROUGH", l, c);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefTestNonNull(HeapType::Concrete(boolean)),
        If(result),
        I32Const(STRIKE),
        I32Const(0),
    ]);
    field(boolean, 0, tmp, c);
    c.extend([Select, Else, I32Const(0), End, I32Or]);
    for (name, shift) in [
        ("UNDERLINE", UNDERLINE_SHIFT),
        ("INPUT_METHOD_UNDERLINE", IM_UNDERLINE_SHIFT),
    ] {
        field(class, 6, font, c);
        key(name, l, c);
        c.extend([
            Call(get),
            LocalTee(tmp),
            RefTestNonNull(HeapType::Concrete(int)),
            If(result),
        ]);
        field(int, 0, tmp, c);
        c.extend([I32Const(1), I32Add, I32Const(shift), I32Shl, I32Const(0)]);
        field(int, 0, tmp, c);
        c.extend([I32Const(5), I32LeU, Select, Else, I32Const(0), End, I32Or]);
    }
    c.push(End);
    if (9..25).contains(&l.classes.target_release()) {
        c.extend([I32Const(SPACE_FOR_IGNORABLES), I32Or]);
    }
    Ok(())
}

pub(in crate::wasm::bytecode::desktop) fn tracking<R: Read + Seek>(
    font: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(FACE);
    let float = l.classes.load_builtin(Builtin::Wrapper(Primitive::Float));
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let result = BlockType::Result(ValType::F32);
    field(class, 6, font, c);
    c.extend([RefIsNull, If(result), F32Const(0f32.into()), Else]);
    init_keys(l, c);
    field(class, 6, font, c);
    key("TRACKING", l, c);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefTestNonNull(HeapType::Concrete(float)),
        If(result),
    ]);
    field(float, 0, tmp, c);
    c.extend([Else, F32Const(0f32.into()), End, End]);
    Ok(())
}

// Font flags describe the requested attributes. An explicit transform can
// cancel a width adjustment while both still count toward isTransformed().
fn attribute_flag<R: Read + Seek>(
    class: u32,
    font: u32,
    transformed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let contains = virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", l)?;
    field(class, 6, font, c);
    c.extend([
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
    ]);
    field(class, 6, font, c);
    if transformed {
        key("SUPERSCRIPT", l, c);
        c.push(Call(contains));
    } else {
        c.push(Call(virtual_call(MAP, "size", "()I", l)?));
    }
    field(class, 6, font, c);
    key("WIDTH", l, c);
    c.extend([
        Call(contains),
        if transformed { I32Or } else { I32GtS },
        End,
    ]);
    if transformed {
        field(class, 5, font, c);
        c.extend([RefIsNull, I32Eqz, I32Or]);
    }
    Ok(())
}

fn materialize(class: u32, font: u32, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(font), cast(class), I32Const(1)]);
    set(class, HAS_VALUES, c);
}

fn normalize_family<R: Read + Seek>(
    class: u32,
    font: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, HAS_VALUES, font, c);
    c.extend([
        LocalGet(name),
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        I32And,
        If(BlockType::Empty),
        literal("Default", l),
        LocalSet(name),
        End,
    ]);
    Ok(())
}

fn normalize_size(class: u32, font: u32, points: u32, c: &mut Vec<W<'static>>) {
    field(class, HAS_VALUES, font, c);
    c.extend([
        LocalGet(points),
        F32Const(0f32.into()),
        F32Ge,
        I32Eqz,
        I32And,
        If(BlockType::Empty),
        F32Const(12f32.into()),
        LocalSet(points),
        End,
    ]);
}

fn rounded_size(points: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(points),
        F64PromoteF32,
        F64Const(0.5f64.into()),
        F64Add,
        I32TruncSatF64S,
    ]);
}

fn from_map<R: Read + Seek>(
    class: u32,
    factory: bool,
    derive: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = if factory { 0 } else { 1 };
    let obj = map + 1;
    let family = obj + 1;
    let style = obj + 2;
    let size = obj + 3;
    let tmp = obj + 4;
    let base = obj + 5;
    let attrs = obj + 6;
    let weight = attrs + 3;
    let posture = attrs + 4;
    let defined = attrs + 5;
    let contains = virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", l)?;
    let remove = virtual_call(MAP, "remove", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let (hash, hash_init) = collections::constructor(class, HASH, "()V", l)?;
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let put_all = virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", l)?;
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    init_keys(l, c);
    if factory {
        nonnull(0, l, c);
        c.push(LocalGet(0));
        key("FONT", l, c);
        c.extend([
            Call(get),
            LocalTee(tmp),
            RefTestNonNull(HeapType::Concrete(class)),
            If(BlockType::Empty),
            LocalGet(tmp),
            LocalSet(base),
            LocalGet(map),
            Call(virtual_call(MAP, "size", "()I", l)?),
            I32Const(1),
            I32Eq,
            If(BlockType::Empty),
            LocalGet(base),
            Return,
            End,
            End,
        ]);
    }
    if derive {
        c.extend([
            LocalGet(0),
            LocalSet(base),
            LocalGet(map),
            RefIsNull,
            If(BlockType::Empty),
            LocalGet(base),
            Return,
            End,
        ]);
    }
    c.extend([LocalGet(base), RefIsNull, I32Eqz, If(BlockType::Empty)]);
    {
        materialize(class, base, c);
        for (slot, dest) in [
            (0, family),
            (1, style),
            (2, size),
            (WEIGHT, weight),
            (POSTURE, posture),
            (SECONDARY, defined),
        ] {
            field(class, slot, base, c);
            c.push(LocalSet(dest));
        }
        normalize_size(class, base, size, c);
        normalize_family(class, base, family, l, c)?;
    }
    c.extend([
        Else,
        literal("Default", l),
        LocalSet(family),
        F32Const(12.0.into()),
        LocalSet(size),
        End,
    ]);
    c.extend([LocalGet(map), RefIsNull, I32Eqz, If(BlockType::Empty)]);
    if factory {
        c.extend([LocalGet(base), RefIsNull, If(BlockType::Empty)]);
    }
    for k in ["FAMILY", "SIZE", "WEIGHT", "POSTURE"] {
        c.push(LocalGet(map));
        key(k, l, c);
        c.extend([Call(contains), If(BlockType::Empty)]);
        match k {
            "FAMILY" => c.extend([literal("Default", l), LocalSet(family)]),
            "SIZE" => c.extend([F32Const(12f32.into()), LocalSet(size)]),
            _ => {
                let (slot, bit) = if k == "WEIGHT" {
                    (weight, 1)
                } else {
                    (posture, 2)
                };
                c.extend([
                    F32Const(0f32.into()),
                    LocalSet(slot),
                    LocalGet(style),
                    I32Const(!bit),
                    I32And,
                    LocalSet(style),
                ]);
            }
        }
        c.push(LocalGet(map));
        key(k, l, c);
        let ty = if k == "FAMILY" {
            Builtin::String
        } else {
            Builtin::Number
        };
        c.extend([
            Call(get),
            LocalTee(tmp),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(ty))),
            If(BlockType::Empty),
            LocalGet(tmp),
        ]);
        if k == "FAMILY" {
            c.extend([
                Call(virtual_call(
                    Builtin::String,
                    "trim",
                    "()Ljava/lang/String;",
                    l,
                )?),
                LocalTee(tmp),
                Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                I32Eqz,
                If(BlockType::Empty),
                LocalGet(tmp),
                LocalSet(family),
                End,
            ]);
        } else {
            c.push(Call(virtual_call(Builtin::Number, "floatValue", "()F", l)?));
            if k == "SIZE" {
                c.extend([
                    LocalTee(attrs + 1),
                    F32Const(0f32.into()),
                    F32Ge,
                    If(BlockType::Empty),
                    LocalGet(attrs + 1),
                    LocalSet(size),
                    End,
                ]);
            } else {
                let (mask, limit, slot, default) = if k == "WEIGHT" {
                    (1, 2f32, weight, 1f32)
                } else {
                    (2, 0.2f32, posture, 0f32)
                };
                // AttributeValues accepts 0 < weight < 10 and -1 <= posture <= 1.
                c.push(LocalSet(slot));
                if k == "WEIGHT" {
                    c.extend([
                        LocalGet(slot),
                        F32Const(0f32.into()),
                        F32Gt,
                        LocalGet(slot),
                        F32Const(10f32.into()),
                        F32Lt,
                        I32And,
                    ]);
                } else {
                    c.extend([LocalGet(slot), F32Abs, F32Const(1f32.into()), F32Le]);
                }
                c.extend([
                    I32Eqz,
                    If(BlockType::Empty),
                    F32Const(default.into()),
                    LocalSet(slot),
                    End,
                    LocalGet(slot),
                    F32Const(limit.into()),
                    F32Ge,
                    I32Const(mask),
                    I32Mul,
                    LocalGet(style),
                    I32Const(!mask),
                    I32And,
                    I32Or,
                    LocalSet(style),
                    // Zero is the sentinel for either canonical style value.
                    LocalGet(slot),
                    F32Const(limit.into()),
                    F32Eq,
                    LocalGet(slot),
                    F32Const(default.into()),
                    F32Eq,
                    I32Or,
                    If(BlockType::Empty),
                    F32Const(0f32.into()),
                    LocalSet(slot),
                    End,
                ]);
            }
        }
        c.extend([End, End]);
    }
    if factory {
        c.push(End);
    }
    c.push(End);
    let (ty, init) = collections::constructor(class, FACE, "(Ljava/lang/String;II)V", l)?;
    c.extend([
        if factory || derive {
            StructNewDefault(ty)
        } else {
            LocalGet(0)
        },
        LocalTee(obj),
        LocalGet(family),
        LocalGet(style),
    ]);
    rounded_size(size, c);
    c.extend([Call(init), LocalGet(obj), cast(class), LocalGet(size)]);
    set(class, 2, c);
    materialize(class, obj, c);
    for (slot, source) in [(WEIGHT, weight), (POSTURE, posture)] {
        c.extend([LocalGet(obj), cast(class), LocalGet(source)]);
        set(class, slot, c);
    }
    c.extend([
        StructNewDefault(hash),
        LocalTee(attrs),
        Call(hash_init),
        LocalGet(base),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
    ]);
    field(class, 0, base, c);
    c.extend([
        LocalGet(family),
        Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        If(BlockType::Empty),
    ]);
    field(class, 7, base, c);
    c.push(If(BlockType::Empty));
    for slot in [3, 7] {
        c.extend([LocalGet(obj), cast(class)]);
        field(class, slot, base, c);
        set(class, slot, c);
    }
    c.extend([End, End, LocalGet(obj), cast(class)]);
    field(class, 5, base, c);
    set(class, 5, c);
    field(class, 6, base, c);
    c.extend([
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(attrs),
        LocalGet(tmp),
        Call(put_all),
        End,
        End,
    ]);
    c.extend([LocalGet(map), RefIsNull, I32Eqz, If(BlockType::Empty)]);
    if factory {
        c.extend([LocalGet(base), RefIsNull, If(BlockType::Empty)]);
    }
    c.push(LocalGet(map));
    key("TRANSFORM", l, c);
    c.extend([
        Call(contains),
        If(BlockType::Empty),
        LocalGet(obj),
        cast(class),
        NIL,
    ]);
    set(class, 5, c);
    c.push(LocalGet(map));
    key("TRANSFORM", l, c);
    let ta = Builtin::Desktop(TransformAttribute);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(ta))),
        If(BlockType::Empty),
        LocalGet(tmp),
        Call(virtual_call(
            ta,
            "getTransform",
            "()Ljava/awt/geom/AffineTransform;",
            l,
        )?),
        LocalSet(tmp),
        End,
        LocalGet(tmp),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(TX))),
        If(BlockType::Empty),
        LocalGet(tmp),
        Call(virtual_call(TX, "isIdentity", "()Z", l)?),
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(obj),
        cast(class),
    ]);
    copy_transform(tmp, l, c);
    set(class, 5, c);
    c.extend([End, End, End]);
    if factory {
        c.push(End);
    }
    for (index, &k) in ATTRS.iter().enumerate().filter(|(i, _)| *i == 2 || *i >= 6) {
        let bit = 1 << (index + usize::from(index >= 7));
        let primary = bit & SECONDARY_MASK == 0;
        // Skip absent keys. A present null or invalid value resets an inherited
        // value and still defines the key for getAttributes and serialization.
        c.push(Block(BlockType::Empty));
        if factory && primary {
            c.extend([LocalGet(base), RefIsNull, I32Eqz, BrIf(0)]);
        }
        c.push(LocalGet(map));
        key(k, l, c);
        c.extend([Call(contains), I32Eqz, BrIf(0)]);
        if !primary {
            c.extend([LocalGet(defined), I32Const(bit), I32Or, LocalSet(defined)]);
        }
        c.push(LocalGet(attrs));
        key(k, l, c);
        c.extend([Call(remove), Drop, LocalGet(map)]);
        key(k, l, c);
        c.extend([Call(get), LocalTee(tmp), RefIsNull, BrIf(0)]);
        normalize(k, tmp, attrs + 1, attrs + 2, l, c)?;
        c.push(LocalGet(attrs));
        key(k, l, c);
        c.extend([LocalGet(tmp), Call(put), Drop, End]);
    }
    c.extend([
        End,
        LocalGet(attrs),
        Call(virtual_call(MAP, "size", "()I", l)?),
        If(BlockType::Empty),
        LocalGet(obj),
        cast(class),
        LocalGet(attrs),
    ]);
    set(class, 6, c);
    c.extend([End, LocalGet(obj), cast(class), LocalGet(defined)]);
    set(class, SECONDARY, c);
    if factory || derive {
        c.push(LocalGet(obj));
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::F32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::F32,
        ValType::I32,
        ValType::F32,
        ValType::F32,
        ValType::I32,
    ])
}
fn attributes<R: Read + Seek>(
    class: u32,
    keys: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    init_keys(l, c);
    if keys {
        for k in ATTRS {
            key(k, l, c);
        }
        c.push(ArrayNewFixed {
            array_type_index: l
                .classes
                .load("[Ljava/text/AttributedCharacterIterator$Attribute;")?,
            array_size: ATTRS.len() as u32,
        });
        return Ok(vec![]);
    }
    materialize(class, 0, c);
    let (ty, init) = collections::constructor(class, HASH, "()V", l)?;
    c.extend([StructNewDefault(ty), LocalTee(1), Call(init)]);
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    for k in [
        "FAMILY",
        "SIZE",
        "WEIGHT",
        "POSTURE",
        "WIDTH",
        "TRANSFORM",
        "SUPERSCRIPT",
        "TRACKING",
    ] {
        c.push(LocalGet(1));
        key(k, l, c);
        match k {
            "FAMILY" => {
                c.push(NIL);
                field(class, 0, 0, c);
                field(class, 0, 0, c);
                c.extend([literal("Default", l), Call(l.string_equals())]);
                field(class, 0, 0, c);
                c.extend([
                    Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                    I32Or,
                    TypedSelect(PAYLOAD),
                ]);
            }
            "SIZE" => {
                field(class, 2, 0, c);
                c.extend([F32Const(12f32.into()), F32Eq]);
                field(class, 2, 0, c);
                c.extend([
                    F32Const(0f32.into()),
                    F32Ge,
                    I32Eqz,
                    I32Or,
                    If(BlockType::Result(PAYLOAD)),
                    NIL,
                    Else,
                ]);
                field(class, 2, 0, c);
                c.extend([Call(l.wrapper_factory(Primitive::Float)), End]);
            }
            "WEIGHT" | "POSTURE" => {
                let (bit, name, slot) = if k == "WEIGHT" {
                    (1, "WEIGHT_BOLD", WEIGHT)
                } else {
                    (2, "POSTURE_OBLIQUE", POSTURE)
                };
                field(class, slot, 0, c);
                c.extend([F32Const(0f32.into()), F32Ne, If(BlockType::Result(PAYLOAD))]);
                field(class, slot, 0, c);
                c.extend([Call(l.wrapper_factory(Primitive::Float)), Else]);
                field(class, 1, 0, c);
                c.extend([I32Const(bit), I32And, If(BlockType::Result(PAYLOAD))]);
                key(name, l, c);
                c.extend([Else, NIL, End, End]);
            }
            "TRANSFORM" => {
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Desktop(TransformAttribute),
                    "(Ljava/awt/geom/AffineTransform;)V",
                    l,
                )?;
                field(class, 5, 0, c);
                c.extend([
                    LocalTee(2),
                    RefIsNull,
                    If(BlockType::Result(PAYLOAD)),
                    NIL,
                    Else,
                    StructNewDefault(ty),
                    LocalTee(3),
                    LocalGet(2),
                    Call(init),
                    LocalGet(3),
                    End,
                ]);
            }
            _ => c.push(NIL),
        }
        c.extend([Call(put), Drop]);
    }
    // The public map includes null entries for explicitly defined defaults.
    for (i, &name) in ATTRS.iter().enumerate().take(21).skip(7) {
        field(class, SECONDARY, 0, c);
        c.extend([
            I32Const(1 << (i + 1)),
            I32And,
            If(BlockType::Empty),
            LocalGet(1),
        ]);
        key(name, l, c);
        c.extend([NIL, Call(put), Drop, End]);
    }
    field(class, 6, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", l)?),
        LocalGet(2),
    ]);
    // BIDI_DEFAULT_RIGHT_TO_LEFT affects layout but has no Boolean equivalent.
    key("RUN_DIRECTION", l, c);
    c.extend([
        Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Wrapper(Primitive::Int)),
        )),
        If(BlockType::Empty),
        LocalGet(1),
    ]);
    key("RUN_DIRECTION", l, c);
    c.extend([NIL, Call(put), Drop, End, End, LocalGet(1)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD])
}

// Keep the explicit transform separate so deriveFont(size) recalculates
// the baseline offset and getAttributes() can round-trip the original map.
fn transform<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (matrix, attrs, tmp, level) = (1, 2, 3, 4);
    let tx = l.builtin_instance(TX);
    field(class, 5, 0, c);
    c.extend([LocalTee(matrix), RefIsNull, If(BlockType::Result(PAYLOAD))]);
    super::super::affine::identity(l, c);
    c.push(Else);
    copy_transform(matrix, l, c);
    c.extend([End, LocalSet(matrix)]);
    field(class, 6, 0, c);
    c.extend([LocalTee(attrs), RefIsNull, I32Eqz, If(BlockType::Empty)]);
    let get = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    let scale = virtual_call(TX, "scale", "(DD)V", l)?;
    c.push(LocalGet(attrs));
    key("SUPERSCRIPT", l, c);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
    ]);
    field(
        l.classes.load_builtin(Builtin::Wrapper(Primitive::Int)),
        0,
        tmp,
        c,
    );
    c.push(LocalSet(level));
    // Each successive level has two thirds of the preceding point size.
    // Baseline shifts are measured in the original, unscaled coordinates.
    for i in 1..=7 {
        let factor = (2.0_f64 / 3.0).powf(i as f64);
        let shift = (1.125 * (1.0 - factor)) as f32 as f64;
        c.extend([
            LocalGet(level),
            I32Const(i),
            I32Eq,
            LocalGet(level),
            I32Const(-i),
            I32Eq,
            I32Or,
            If(BlockType::Empty),
            LocalGet(matrix),
            F64Const(factor.into()),
            F64Const(factor.into()),
            Call(scale),
            LocalGet(matrix),
            cast(tx),
        ]);
        field(tx, 5, matrix, c);
        c.extend([
            F64Const(shift.into()),
            F64Const((-shift).into()),
            LocalGet(level),
            I32Const(0),
            I32LtS,
            Select,
        ]);
        field(class, 2, 0, c);
        c.extend([F64PromoteF32, F64Mul, F64Add]);
        set(tx, 5, c);
        c.push(End);
    }
    c.extend([End, LocalGet(attrs)]);
    key("WIDTH", l, c);
    c.extend([
        Call(get),
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(matrix),
    ]);
    field(
        l.classes.load_builtin(Builtin::Wrapper(Primitive::Float)),
        0,
        tmp,
        c,
    );
    c.extend([
        F64PromoteF32,
        F64Const(1.0.into()),
        Call(scale),
        End,
        End,
        LocalGet(matrix),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

// A plain face remains a valid strike. Attach the derived matrix only for
// font operations that consume metrics, positioning or outlines.
pub(super) fn strike<R: Read + Seek>(
    font: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(FACE);
    for slot in [5, 6] {
        field(class, slot, font, c);
        c.push(RefIsNull);
    }
    c.extend([I32And, If(BlockType::Result(EXT))]);
    field(class, 3, font, c);
    c.push(Else);
    field(class, 3, font, c);
    c.push(RefAsNonNull);
    matrix_fields(font, tmp, false, l, c)?;
    c.extend([Call(l.import(Import::FontStrike)), End, RefAsNonNull]);
    Ok(())
}

// Styled runs use a packed int array. Preserve all bits of each coefficient
// so the single-font and styled paths quantize the same strike size.
pub(in crate::wasm::bytecode::desktop) fn matrix_fields<R: Read + Seek>(
    font: u32,
    tmp: u32,
    packed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(FACE);
    c.extend([
        LocalGet(font),
        Call(virtual_call(
            FACE,
            "getTransform",
            "()Ljava/awt/geom/AffineTransform;",
            l,
        )?),
        LocalSet(tmp),
    ]);
    let tx = l.classes.load_builtin(TX);
    for slot in 0..6 {
        field(tx, slot, tmp, c);
        if packed {
            c.extend([I64ReinterpretF64, I32WrapI64]);
            field(tx, slot, tmp, c);
            c.extend([I64ReinterpretF64, I64Const(32), I64ShrU, I32WrapI64]);
        }
    }
    field(class, 6, font, c);
    c.extend([
        LocalTee(tmp),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
        LocalGet(tmp),
    ]);
    // Preserve the level, not just its presence. The glyph transform
    // includes script scaling, while underline and strike metrics do not.
    key("SUPERSCRIPT", l, c);
    c.extend([
        Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(tmp),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
    ]);
    field(
        l.classes.load_builtin(Builtin::Wrapper(Primitive::Int)),
        0,
        tmp,
        c,
    );
    c.extend([End, End]);
    Ok(())
}

// Called inside one block per attribute. Branching out leaves the default
// in place. The stored map contains only validated, non-default values.
fn normalize<R: Read + Seek>(
    name: &str,
    value: u32,
    float: u32,
    integer: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let int = Builtin::Wrapper(Primitive::Int);
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    let expected = match name {
        "WIDTH" | "TRACKING" | "JUSTIFICATION" => Builtin::Number,
        "CHAR_REPLACEMENT" => Builtin::Desktop(GraphicAttribute),
        "FOREGROUND" | "BACKGROUND" => Builtin::Desktop(Paint),
        "STRIKETHROUGH" | "SWAP_COLORS" => boolean,
        "NUMERIC_SHAPING" => Builtin::Desktop(NumericShaper),
        "INPUT_METHOD_HIGHLIGHT" => {
            let annotation = Builtin::Text(text::Class::Annotation);
            c.extend([
                LocalGet(value),
                RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(annotation))),
                If(BlockType::Empty),
                LocalGet(value),
                Call(virtual_call(
                    annotation,
                    "getValue",
                    "()Ljava/lang/Object;",
                    l,
                )?),
                LocalSet(value),
                End,
            ]);
            Builtin::Desktop(InputMethodHighlight)
        }
        "RUN_DIRECTION" => {
            let ty = l.classes.load_builtin(int);
            c.extend([
                LocalGet(value),
                RefTestNonNull(HeapType::Concrete(ty)),
                If(BlockType::Empty),
            ]);
            field(ty, 0, value, c);
            c.extend([
                I32Extend8S,
                LocalTee(integer),
                I32Const(-1),
                I32Eq,
                If(BlockType::Empty),
                LocalGet(integer),
                Call(l.wrapper_factory(Primitive::Int)),
                LocalSet(value),
                Else,
                LocalGet(integer),
                I32Const(1),
                I32GtU,
                BrIf(2),
                LocalGet(integer),
                Call(l.wrapper_factory(Primitive::Boolean)),
                LocalSet(value),
                End,
                Else,
                LocalGet(value),
                RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(boolean))),
                I32Eqz,
                BrIf(1),
                End,
            ]);
            return Ok(());
        }
        _ => int,
    };
    let ty = l.classes.load_builtin(expected);
    c.push(LocalGet(value));
    l.type_test(ty, c);
    c.extend([I32Eqz, BrIf(0)]);
    if expected == Builtin::Number {
        c.extend([
            LocalGet(value),
            Call(virtual_call(Builtin::Number, "floatValue", "()F", l)?),
            LocalSet(float),
        ]);
        if name == "JUSTIFICATION" {
            c.extend([
                LocalGet(float),
                F32Const(0f32.into()),
                F32Max,
                F32Const(1f32.into()),
                F32Min,
                LocalSet(float),
            ]);
        } else {
            let width = name == "WIDTH";
            c.extend([
                LocalGet(float),
                F32Const(if width { 0.5f32 } else { -1f32 }.into()),
                F32Ge,
                LocalGet(float),
                F32Const(10f32.into()),
                if width { F32Lt } else { F32Le },
                I32And,
                I32Eqz,
                BrIf(0),
            ]);
        }
        let default = if name == "TRACKING" { 0f32 } else { 1f32 };
        c.extend([
            LocalGet(float),
            F32Const(default.into()),
            F32Eq,
            BrIf(0),
            LocalGet(float),
            Call(l.wrapper_factory(Primitive::Float)),
            LocalSet(value),
        ]);
    } else if expected == int {
        let (min, max) = match name {
            "SUPERSCRIPT" => (-7, 7),
            "BIDI_EMBEDDING" => (-61, 61),
            "UNDERLINE" | "INPUT_METHOD_UNDERLINE" => (0, 5),
            "KERNING" | "LIGATURES" => (1, 1),
            _ => unreachable!(),
        };
        field(ty, 0, value, c);
        c.extend([
            I32Extend8S,
            LocalTee(integer),
            I32Const(min),
            I32Sub,
            I32Const(max - min),
            I32GtU,
            BrIf(0),
        ]);
        if min < 0 {
            c.extend([LocalGet(integer), I32Eqz, BrIf(0)]);
        }
        c.extend([
            LocalGet(integer),
            Call(l.wrapper_factory(Primitive::Int)),
            LocalSet(value),
        ]);
    } else if expected == boolean {
        field(ty, 0, value, c);
        c.extend([I32Eqz, BrIf(0)]);
    }
    Ok(())
}

//! Font identity, derivation and Java text attributes.
use super::*;
use crate::wasm::bytecode::{NIL, boxing::Primitive, collections, text};
use W::*;

const FACE: Builtin = Builtin::Desktop(Font);
const KEY: Builtin = Builtin::Text(text::Class::TextAttribute);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const HASH: Builtin = Builtin::Collections(collections::Class::HashMap);
const ATTRS: &[&str] = &[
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
                if tx {
                    c.extend([LocalGet(arg), RefIsNull]);
                    fail(Builtin::IllegalArgumentException, l, c);
                }
                let name = arg + u32::from(tx || size);
                locals.push(PAYLOAD);
                field(class, 0, 0, c);
                c.push(LocalTee(name));
                if style {
                    c.push(LocalGet(1));
                } else {
                    field(class, 1, 0, c);
                }
                if size {
                    c.push(LocalGet(arg));
                } else {
                    field(class, 2, 0, c);
                }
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
                if size {
                    c.extend([LocalGet(arg), F32Const(0.5.into()), F32Add, I32TruncSatF32S]);
                } else {
                    field(class, 4, 0, c);
                }
                if tx {
                    copy_transform(arg, l, c);
                } else {
                    field(class, 5, 0, c);
                }
                field(class, 6, 0, c);
                field(class, 7, 0, c);
                c.push(StructNew(l.builtin_instance(FACE)));
            }
            Self::Transform(check) => return transform(class, check, l, c),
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
                for arg in [0, 1] {
                    field(class, 6, arg, c);
                }
                c.extend([
                    Call(static_call(
                        class,
                        Builtin::Objects,
                        "equals",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                        l,
                    )?),
                    I32And,
                ]);
                let tx =
                    virtual_call(FACE, "getTransform", "()Ljava/awt/geom/AffineTransform;", l)?;
                c.extend([
                    LocalGet(0),
                    Call(tx),
                    LocalGet(1),
                    Call(tx),
                    Call(virtual_call(TX, "equals", "(Ljava/lang/Object;)Z", l)?),
                    I32And,
                ]);
            }
            Self::FromMap(factory, derive) => return from_map(class, factory, derive, l, c),
            Self::Attributes(keys) => return attributes(class, keys, l, c),
            Self::Layout => {
                // Width changes the matrix, but does not require text layout.
                field(class, 6, 0, c);
                c.extend([
                    LocalTee(1),
                    RefIsNull,
                    If(BlockType::Result(ValType::I32)),
                    I32Const(0),
                    Else,
                    LocalGet(1),
                    Call(virtual_call(MAP, "size", "()I", l)?),
                    LocalGet(1),
                ]);
                key("WIDTH", l, c);
                c.extend([
                    Call(virtual_call(
                        MAP,
                        "containsKey",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    I32GtS,
                    End,
                ]);
                locals.push(PAYLOAD);
            }
        }
        Ok(locals)
    }
}
fn key<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(GlobalGet(l.object_constant(KEY, name).index));
}
fn init_keys<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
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
    c.extend([Call(get), RefIsNull, I32Eqz, I32Const(HAS_FOREGROUND), I32Mul, I32Or]);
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
        for (slot, dest) in [(0, family), (1, style), (2, size)] {
            field(class, slot, base, c);
            c.push(LocalSet(dest));
        }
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
            c.push(LocalSet(family));
        } else {
            c.push(Call(virtual_call(Builtin::Number, "floatValue", "()F", l)?));
            if k == "SIZE" {
                c.push(LocalSet(size));
            } else {
                let (mask, limit) = if k == "WEIGHT" {
                    (1, 2f32)
                } else {
                    (2, 0.2f32)
                };
                c.extend([
                    F32Const(limit.into()),
                    F32Ge,
                    I32Const(mask),
                    I32Mul,
                    LocalGet(style),
                    I32Const(!mask),
                    I32And,
                    I32Or,
                    LocalSet(style),
                ]);
            }
        }
        c.push(End);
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
        LocalGet(size),
        F32Const(0.5.into()),
        F32Add,
        I32TruncSatF32S,
        Call(init),
        LocalGet(obj),
        cast(class),
        LocalGet(size),
    ]);
    set(class, 2, c);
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
        LocalGet(obj),
        cast(class),
    ]);
    copy_transform(tmp, l, c);
    set(class, 5, c);
    c.push(End);
    if factory {
        c.push(End);
    }
    for k in std::iter::once(&"WIDTH").chain(&ATTRS[6..]) {
        // An explicit FONT supplies primary attributes, including these features.
        let primary = factory
            && matches!(
                *k,
                "WIDTH" | "SUPERSCRIPT" | "KERNING" | "LIGATURES" | "TRACKING"
            );
        if primary {
            c.extend([LocalGet(base), RefIsNull, If(BlockType::Empty)]);
        }
        c.push(LocalGet(map));
        key(k, l, c);
        c.extend([
            Call(get),
            LocalTee(tmp),
            RefIsNull,
            I32Eqz,
            If(BlockType::Empty),
        ]);
        if matches!(*k, "WIDTH" | "SUPERSCRIPT") {
            // Replacing a derived attribute with its default clears the inherited value.
            c.push(LocalGet(attrs));
            key(k, l, c);
            c.extend([
                Call(virtual_call(
                    MAP,
                    "remove",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                Drop,
                LocalGet(tmp),
                RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::Number))),
                If(BlockType::Empty),
                LocalGet(tmp),
            ]);
            if *k == "WIDTH" {
                let w = attrs + 1;
                c.extend([
                    Call(virtual_call(Builtin::Number, "floatValue", "()F", l)?),
                    LocalTee(w),
                    F32Const(0.5.into()),
                    F32Ge,
                    LocalGet(w),
                    F32Const(10.0.into()),
                    F32Lt,
                    I32And,
                    LocalGet(w),
                    F32Const(1.0.into()),
                    F32Ne,
                    I32And,
                    If(BlockType::Empty),
                    LocalGet(w),
                    Call(l.wrapper_factory(Primitive::Float)),
                    LocalSet(tmp),
                ]);
            } else {
                let level = attrs + 2;
                c.extend([
                    Call(virtual_call(Builtin::Number, "intValue", "()I", l)?),
                    LocalTee(level),
                    I32Const(7),
                    I32Add,
                    I32Const(14),
                    I32LeU,
                    LocalGet(level),
                    I32Const(0),
                    I32Ne,
                    I32And,
                    If(BlockType::Empty),
                    LocalGet(level),
                    Call(l.wrapper_factory(Primitive::Int)),
                    LocalSet(tmp),
                ]);
            }
        }
        c.push(LocalGet(attrs));
        key(k, l, c);
        c.extend([LocalGet(tmp), Call(put), Drop, End]);
        if matches!(*k, "WIDTH" | "SUPERSCRIPT") {
            c.extend([End, End]);
        }
        if primary {
            c.push(End);
        }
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
    c.push(End);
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
            "FAMILY" => field(class, 0, 0, c),
            "SIZE" => {
                field(class, 2, 0, c);
                c.push(Call(l.wrapper_factory(Primitive::Float)));
            }
            "WEIGHT" | "POSTURE" => {
                let (bit, name) = if k == "WEIGHT" {
                    (1, "WEIGHT_BOLD")
                } else {
                    (2, "POSTURE_OBLIQUE")
                };
                field(class, 1, 0, c);
                c.extend([I32Const(bit), I32And, If(BlockType::Result(PAYLOAD))]);
                key(name, l, c);
                c.extend([Else, NIL, End]);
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
    field(class, 6, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", l)?),
        End,
        LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD])
}

// Keep the explicit transform separate so deriveFont(size) recalculates
// the baseline offset and getAttributes() can round-trip the original map.
fn transform<R: Read + Seek>(
    class: u32,
    check: bool,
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
    if check {
        c.extend([Call(virtual_call(TX, "isIdentity", "()Z", l)?), I32Eqz]);
    }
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
        Call(virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?),
        LocalTee(tmp),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
    ]);
    field(l.classes.load_builtin(Builtin::Wrapper(Primitive::Int)), 0, tmp, c);
    c.extend([End, End]);
    Ok(())
}

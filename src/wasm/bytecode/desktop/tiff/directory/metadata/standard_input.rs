//! Import the standard ImageIO tree through the public DOM interfaces.
use super::*;

// Locals 3 and 4 are ITEM and KEY in the shared attribute reader.
const SECTION: u32 = 2;
const GROUP: u32 = 5;
const NAME: u32 = 6;
const DIR_REF: u32 = 7;
const FIELD_REF: u32 = 8;
const DATA: u32 = 9;
const TOKENS: u32 = 10;
const TEXT: u32 = 11;
const TAG_ID: u32 = 12;
const VALUE: u32 = 13;
const PHOTO: u32 = 14;
const WHITE: u32 = 15;
const SAMPLE_FORMAT: u32 = 16;
const COUNT: u32 = 17;
const I: u32 = 18;
const BITS: u32 = 19;
const PRESENT: u32 = 20;
const ASPECT: u32 = 21;
const X_SIZE: u32 = 22;
const Y_SIZE: u32 = 23;
const X_POS: u32 = 24;
const Y_POS: u32 = 25;
const PALETTE: u32 = 26;
const CHANNELS: u32 = 27;
const BIT_VALUES: u32 = 28;
const INDEXED: u32 = 29;
const PLANE_SIZE: u32 = 30;
const INTERPRETATIONS: u32 = 34;
const MASK: u32 = 35;

pub(in super::super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let dom = Builtin::by_name("org/w3c/dom/Node").unwrap();
    let name = virtual_call(dom, "getNodeName", STRING, l)?;
    let first = virtual_call(dom, "getFirstChild", "()Lorg/w3c/dom/Node;", l)?;
    let next = virtual_call(dom, "getNextSibling", "()Lorg/w3c/dom/Node;", l)?;
    let int = static_call(class, INT, "parseInt", "(Ljava/lang/String;)I", l)?;
    let equals = l.string_equals();
    let insensitive = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    let get = virtual_call(DIR, "getTag", "(I)Ljavax/imageio/plugins/tiff/TIFFTag;", l)?;
    let aliases = [
        ("author", 315, 31),
        ("description", 270, 32),
        ("title", 269, 33),
    ];
    let add = virtual_call(DIR, "addTIFFField", INSERT, l)?;
    let (field_ty, scalar) =
        collections::constructor(class, FIELD, "(Ljavax/imageio/plugins/tiff/TIFFTag;J)V", l)?;
    let (_, array) = collections::constructor(
        class,
        FIELD,
        "(Ljavax/imageio/plugins/tiff/TIFFTag;IILjava/lang/Object;)V",
        l,
    )?;
    let chars = l.classes.load("[C")?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let store = |tag: W<'static>, kind: i32, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(DIR_REF),
            W::StructNewDefault(field_ty),
            W::LocalTee(FIELD_REF),
            W::LocalGet(DIR_REF),
            tag,
            W::Call(get),
        ]);
        if kind == 0 {
            c.extend([W::LocalGet(VALUE), W::I64ExtendI32S, W::Call(scalar)]);
        } else {
            c.extend([
                W::I32Const(kind),
                W::LocalGet(COUNT),
                W::LocalGet(DATA),
                W::Call(array),
            ]);
        }
        c.extend([W::LocalGet(FIELD_REF), W::Call(add)]);
    };
    let when = |slot, key: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([
            literal(key, l),
            W::LocalGet(slot),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
    };
    let map =
        |entries: &[(&str, i32)], local, compare, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
            for (label, value) in entries {
                c.extend([
                    literal(label, l),
                    W::LocalGet(KEY),
                    W::Call(compare),
                    W::If(BlockType::Empty),
                    W::I32Const(*value),
                    W::LocalSet(local),
                    W::End,
                ]);
            }
        };
    let longs = l.classes.load("[J")?;
    let mapped = |key: &str,
                  tag,
                  entries: &[(&str, i32)],
                  compare,
                  l: &mut Linker<R>,
                  c: &mut Vec<W<'static>>| {
        when(NAME, key, l, c);
        c.extend([W::I32Const(0), W::LocalSet(VALUE)]);
        map(entries, VALUE, compare, l, c);
        c.extend([W::LocalGet(VALUE), W::If(BlockType::Empty)]);
        // NewSubfileType permits LONG only. The scalar constructor chooses
        // SHORT for these small values, so provide a typed one-element array.
        if tag == 254 {
            c.extend([
                W::LocalGet(VALUE),
                W::I64ExtendI32U,
                W::ArrayNewFixed {
                    array_type_index: longs,
                    array_size: 1,
                },
                W::LocalSet(DATA),
                W::I32Const(1),
                W::LocalSet(COUNT),
            ]);
            store(W::I32Const(tag), 4, c);
        } else {
            store(W::I32Const(tag), 0, c);
        }
        c.extend([W::End, W::End]);
    };
    c.extend([
        W::LocalGet(1),
        W::Call(name),
        literal(STANDARD, l),
        W::Call(equals),
        W::I32Eqz,
    ]);
    c.push(W::If(BlockType::Empty));
    tree_error(
        class,
        1,
        FIELD_REF,
        literal(&format!("Root must be {STANDARD}"), l),
        l,
        c,
    )?;
    c.push(W::End);
    field(class, 7, 0, c);
    c.extend([
        W::LocalSet(DIR_REF),
        W::I32Const(-1),
        W::LocalSet(PHOTO),
        W::LocalGet(1),
        W::Call(first),
        W::LocalSet(SECTION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(SECTION),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(SECTION),
        W::Call(name),
        W::LocalSet(GROUP),
        W::LocalGet(SECTION),
        W::Call(first),
        W::LocalSet(ITEM),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITEM),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(ITEM),
        W::Call(name),
        W::LocalSet(NAME),
    ]);
    attribute("value", l, c)?;
    // Count nodes while visiting the tree. The Document section may precede
    // or follow Chroma. Only an unambiguous mask changes the gray model.
    when(NAME, "SubimageInterpretation", l, c);
    c.extend([
        W::LocalGet(INTERPRETATIONS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INTERPRETATIONS),
        literal("TransparencyMask", l),
        W::LocalGet(KEY),
        W::Call(equals),
        W::LocalSet(MASK),
        W::End,
    ]);
    when(GROUP, "Chroma", l, c);
    when(NAME, "ColorSpaceType", l, c);
    attribute("name", l, c)?;
    // A missing color space (-1) permits BlackIsZero to imply grayscale.
    // An explicit but unknown space (-2) does not.
    c.extend([W::I32Const(-2), W::LocalSet(PHOTO)]);
    map(
        &[
            ("GRAY", 1),
            ("RGB", 2),
            ("YCbCr", 6),
            ("CMYK", 5),
            ("Lab", 8),
        ],
        PHOTO,
        equals,
        l,
        c,
    );
    c.push(W::End);
    when(NAME, "BlackIsZero", l, c);
    c.extend([
        literal("FALSE", l),
        W::LocalGet(KEY),
        W::Call(insensitive),
        W::LocalSet(WHITE),
        W::End,
    ]);
    when(NAME, "NumChannels", l, c);
    c.extend([W::LocalGet(KEY), W::LocalSet(CHANNELS), W::End]);
    when(NAME, "Palette", l, c);
    c.extend([
        W::I32Const(1),
        W::LocalSet(INDEXED),
        W::LocalGet(ITEM),
        W::LocalSet(PALETTE),
        W::I32Const(0),
        W::LocalSet(PLANE_SIZE),
    ]);
    // First size the planes by the largest index. Filling the zeroed array in
    // document order leaves gaps black and the last duplicate wins.
    for fill in [false, true] {
        if fill {
            c.extend([
                W::LocalGet(PLANE_SIZE),
                W::If(BlockType::Empty),
                W::LocalGet(PLANE_SIZE),
                W::I32Const(3),
                W::I32Mul,
                W::LocalTee(COUNT),
                W::ArrayNewDefault(chars),
                W::LocalSet(DATA),
            ]);
        }
        c.extend([
            W::LocalGet(PALETTE),
            W::Call(first),
            W::LocalSet(ITEM),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(ITEM),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(ITEM),
            W::Call(name),
            literal("PaletteEntry", l),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        attribute("index", l, c)?;
        c.extend([
            W::LocalGet(KEY),
            W::Call(int),
            W::LocalTee(I),
            W::I32Const(65535),
            W::I32GtU,
        ]);
        invalid_if(l, c);
        if fill {
            c.extend([W::LocalGet(I), W::LocalGet(PLANE_SIZE), W::I32GeU]);
            invalid_if(l, c);
            for (plane, key) in ["red", "green", "blue"].into_iter().enumerate() {
                attribute(key, l, c)?;
                c.extend([
                    W::LocalGet(DATA),
                    cast(chars),
                    W::LocalGet(I),
                    W::LocalGet(PLANE_SIZE),
                    W::I32Const(plane as i32),
                    W::I32Mul,
                    W::I32Add,
                    W::LocalGet(KEY),
                    W::Call(int),
                    W::I32Const(257),
                    W::I32Mul,
                    W::ArraySet(chars),
                ]);
            }
        } else {
            c.extend([
                W::LocalGet(I),
                W::LocalGet(PLANE_SIZE),
                W::I32GeU,
                W::If(BlockType::Empty),
                W::LocalGet(I),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(PLANE_SIZE),
                W::End,
            ]);
        }
        c.extend([
            W::End,
            W::LocalGet(ITEM),
            W::Call(next),
            W::LocalSet(ITEM),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if fill {
            store(W::I32Const(320), 3, c);
            c.push(W::End);
        }
    }
    c.extend([W::LocalGet(PALETTE), W::LocalSet(ITEM), W::End, W::End]);
    when(GROUP, "Compression", l, c);
    mapped(
        "CompressionTypeName",
        259,
        &[
            ("None", 1),
            ("CCITT RLE", 2),
            ("CCITT T.4", 3),
            ("CCITT T.6", 4),
            ("LZW", 5),
            ("Old JPEG", 6),
            ("JPEG", 7),
            ("ZLib", 8),
            ("PackBits", 32773),
            ("Deflate", 32946),
        ],
        insensitive,
        l,
        c,
    );
    c.push(W::End);
    when(GROUP, "Data", l, c);
    mapped(
        "PlanarConfiguration",
        284,
        &[("PixelInterleaved", 1), ("PlaneInterleaved", 2)],
        equals,
        l,
        c,
    );
    when(NAME, "SampleFormat", l, c);
    when(KEY, "Index", l, c);
    c.extend([W::I32Const(1), W::LocalSet(INDEXED), W::End]);
    map(
        &[
            ("UnsignedIntegral", 1),
            ("SignedIntegral", 2),
            ("Real", 3),
            ("Index", 1),
        ],
        SAMPLE_FORMAT,
        equals,
        l,
        c,
    );
    c.push(W::End);
    let tokens = Builtin::Collections(C::StringTokenizer);
    let (token_ty, init) = collections::constructor(class, tokens, "(Ljava/lang/String;)V", l)?;
    for bits in [true, false] {
        when(NAME, if bits { "BitsPerSample" } else { "SampleMSB" }, l, c);
        c.extend([
            W::StructNewDefault(token_ty),
            W::LocalTee(TOKENS),
            W::LocalGet(KEY),
            W::Call(init),
            W::LocalGet(TOKENS),
            W::Call(virtual_call(tokens, "countTokens", "()I", l)?),
            W::LocalSet(COUNT),
            W::I32Const(0),
            W::LocalSet(I),
        ]);
        if bits {
            c.extend([
                W::LocalGet(COUNT),
                W::ArrayNewDefault(chars),
                W::LocalSet(DATA),
            ]);
        } else {
            c.extend([W::I32Const(2), W::LocalSet(VALUE)]);
        }
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(I),
            W::LocalGet(COUNT),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(TOKENS),
            W::Call(virtual_call(tokens, "nextToken", STRING, l)?),
            W::Call(int),
            W::LocalSet(BITS),
        ]);
        if bits {
            c.extend([
                W::LocalGet(DATA),
                cast(chars),
                W::LocalGet(I),
                W::LocalGet(BITS),
                W::ArraySet(chars),
            ]);
        } else {
            c.extend([
                W::LocalGet(BITS),
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::LocalSet(VALUE),
                W::End,
            ]);
        }
        advance(I, c);
        if bits {
            c.extend([W::LocalGet(DATA), W::LocalSet(BIT_VALUES)]);
        } else {
            store(W::I32Const(266), 0, c);
        }
        c.push(W::End);
    }
    c.push(W::End);
    when(GROUP, "Dimension", l, c);
    let parse = static_call(
        class,
        Builtin::Wrapper(Primitive::Float),
        "parseFloat",
        "(Ljava/lang/String;)F",
        l,
    )?;
    for (slot, key) in [
        (ASPECT, "PixelAspectRatio"),
        (X_SIZE, "HorizontalPixelSize"),
        (Y_SIZE, "VerticalPixelSize"),
        (X_POS, "HorizontalPosition"),
        (Y_POS, "VerticalPosition"),
    ] {
        when(NAME, key, l, c);
        c.extend([
            W::LocalGet(KEY),
            W::Call(parse),
            W::LocalSet(slot),
            W::LocalGet(PRESENT),
            W::I32Const(1 << (slot - ASPECT)),
            W::I32Or,
            W::LocalSet(PRESENT),
            W::End,
        ]);
    }
    mapped(
        "ImageOrientation",
        274,
        &[
            ("Normal", 1),
            ("FlipH", 2),
            ("Rotate180", 3),
            ("FlipV", 4),
            ("FlipHRotate90", 5),
            ("Rotate270", 6),
            ("FlipVRotate90", 7),
            ("Rotate90", 8),
        ],
        equals,
        l,
        c,
    );
    c.push(W::End);
    when(GROUP, "Document", l, c);
    when(NAME, "ImageCreationTime", l, c);
    for (key, separator) in [
        ("year", ""),
        ("month", ":"),
        ("day", ":"),
        ("hour", " "),
        ("minute", ":"),
        ("second", ":"),
    ] {
        attribute(key, l, c)?;
        c.extend([W::LocalGet(KEY), W::RefIsNull]);
        invalid_if(l, c);
        if !separator.is_empty() {
            c.extend([
                literal(separator, l),
                W::LocalGet(KEY),
                W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Empty),
                literal("0", l),
                W::LocalGet(KEY),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(KEY),
                W::End,
            ]);
        }
        c.push(W::LocalGet(KEY));
    }
    c.extend([
        W::Call(l.concatenate_strings(11)),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 1,
        },
        W::LocalSet(DATA),
        W::I32Const(1),
        W::LocalSet(COUNT),
    ]);
    store(W::I32Const(306), 2, c);
    c.push(W::End);
    mapped(
        "SubimageInterpretation",
        254,
        &[
            ("TransparencyMask", 4),
            ("ReducedResolution", 1),
            ("SinglePage", 2),
        ],
        equals,
        l,
        c,
    );
    c.push(W::End);
    when(GROUP, "Transparency", l, c);
    mapped(
        "Alpha",
        338,
        &[("premultiplied", 1), ("nonpremultiplied", 2)],
        equals,
        l,
        c,
    );
    c.push(W::End);
    when(GROUP, "Text", l, c);
    when(NAME, "TextEntry", l, c);
    c.extend([
        W::LocalGet(KEY),
        W::LocalSet(TEXT),
        W::I32Const(0),
        W::LocalSet(TAG_ID),
    ]);
    attribute("keyword", l, c)?;
    c.extend([
        W::LocalGet(KEY),
        W::RefIsNull,
        W::LocalGet(TEXT),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::If(BlockType::Empty),
    ]);
    for (label, _, slot) in aliases {
        c.extend([
            literal(label, l),
            W::LocalGet(KEY),
            W::Call(insensitive),
            W::If(BlockType::Empty),
            W::LocalGet(TEXT),
            W::LocalSet(slot),
            W::End,
        ]);
    }
    map(
        &[
            ("DocumentName", 269),
            ("ImageDescription", 270),
            ("Make", 271),
            ("Model", 272),
            ("PageName", 285),
            ("Software", 305),
            ("Artist", 315),
            ("HostComputer", 316),
            ("InkNames", 333),
            ("Copyright", 33432),
        ],
        TAG_ID,
        insensitive,
        l,
        c,
    );
    c.extend([
        W::LocalGet(TAG_ID),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(COUNT),
        W::LocalGet(TEXT),
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 1,
        },
        W::LocalSet(DATA),
    ]);
    store(W::LocalGet(TAG_ID), 2, c);
    c.extend([W::End, W::End]);
    c.extend([
        W::End,
        W::End,
        W::End,
        W::LocalGet(ITEM),
        W::Call(next),
        W::LocalSet(ITEM),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let find = virtual_call(
        DIR,
        "getTIFFField",
        "(I)Ljavax/imageio/plugins/tiff/TIFFField;",
        l,
    )?;
    // Explicit TIFF keywords take priority over aliases in either order.
    when(GROUP, "Text", l, c);
    for (_, tag, slot) in aliases {
        c.extend([
            W::LocalGet(slot),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(DIR_REF),
            W::I32Const(tag),
            W::Call(find),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::LocalSet(COUNT),
            W::LocalGet(slot),
            W::ArrayNewFixed {
                array_type_index: strings,
                array_size: 1,
            },
            W::LocalSet(DATA),
        ]);
        store(W::I32Const(tag), 2, c);
        c.extend([W::End, W::RefNull(NULL_REF), W::LocalSet(slot), W::End]);
    }
    c.push(W::End);
    when(GROUP, "Dimension", l, c);
    let has = |mask, c: &mut Vec<W<'static>>| {
        c.extend([W::LocalGet(PRESENT), W::I32Const(mask), W::I32And])
    };
    // Derive missing sizes from the ratio but retain the original unit flag.
    has(6, c);
    c.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(3),
        W::Else,
        W::I32Const(1),
        W::End,
        W::LocalSet(VALUE),
    ]);
    store(W::I32Const(296), 0, c);
    has(1, c);
    c.push(W::If(BlockType::Empty));
    has(2, c);
    c.push(W::If(BlockType::Empty));
    has(4, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(X_SIZE),
        W::LocalGet(ASPECT),
        W::F32Div,
        W::LocalSet(Y_SIZE),
        W::End,
        W::Else,
    ]);
    has(4, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::F32Const(1.0.into()),
        W::LocalSet(Y_SIZE),
        W::End,
        W::LocalGet(Y_SIZE),
        W::LocalGet(ASPECT),
        W::F32Mul,
        W::LocalSet(X_SIZE),
        W::End,
        W::End,
    ]);
    for (slot, tag, mask) in [
        (X_SIZE, 282, 3),
        (Y_SIZE, 283, 5),
        (X_POS, 286, 8),
        (Y_POS, 287, 16),
    ] {
        let pos = slot >= X_POS;
        has(mask, c);
        if pos {
            c.extend([
                W::I32Eqz,
                W::I32Eqz,
                W::LocalGet(VALUE),
                W::I32Const(3),
                W::I32Eq,
                W::I32And,
            ]);
        }
        c.push(W::If(BlockType::Empty));
        if pos {
            c.push(W::LocalGet(slot));
        } else {
            c.extend([
                W::F32Const(10.0.into()),
                W::F32Const(1.0.into()),
                W::LocalGet(VALUE),
                W::I32Const(3),
                W::I32Eq,
                W::Select,
                W::LocalGet(slot),
                W::F32Div,
            ]);
        }
        c.extend([
            W::F32Const(10000.0.into()),
            W::F32Mul,
            W::I64TruncSatF32S,
            W::I64Const(if pos { 100000 } else { 10000 }),
            W::ArrayNewFixed {
                array_type_index: longs,
                array_size: 2,
            },
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[[J")?,
                array_size: 1,
            },
            W::LocalSet(DATA),
            W::I32Const(1),
            W::LocalSet(COUNT),
        ]);
        store(W::I32Const(tag), 5, c);
        c.push(W::End);
    }
    c.extend([
        W::I32Const(0),
        W::LocalSet(PRESENT),
        W::End,
        W::LocalGet(SECTION),
        W::Call(next),
        W::LocalSet(SECTION),
        W::Br(0),
        W::End,
        W::End,
    ]);
    // Palette and SampleFormat may follow the channel and bit declarations.
    c.extend([
        W::LocalGet(CHANNELS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INDEXED),
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(CHANNELS),
        W::Call(int),
        W::End,
        W::LocalSet(VALUE),
    ]);
    store(W::I32Const(277), 0, c);
    c.extend([
        W::End,
        W::LocalGet(BIT_VALUES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BIT_VALUES),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::LocalGet(INDEXED),
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::I32Eqz,
    ]);
    invalid_if(l, c);
    c.extend([
        W::I32Const(1),
        W::LocalSet(COUNT),
        W::LocalGet(BIT_VALUES),
        cast(chars),
        W::I32Const(0),
        W::ArrayGetU(chars),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 1,
        },
        W::LocalSet(DATA),
        W::Else,
        W::LocalGet(BIT_VALUES),
        W::LocalSet(DATA),
        W::End,
    ]);
    store(W::I32Const(258), 3, c);
    c.extend([
        W::End,
        W::LocalGet(PLANE_SIZE),
        W::If(BlockType::Empty),
        W::LocalGet(PHOTO),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(3),
        W::LocalSet(PHOTO),
        W::End,
        W::End,
        W::LocalGet(WHITE),
        W::LocalGet(PHOTO),
        W::I32Const(1),
        W::I32Add,
        W::I32Const(2),
        W::I32LeU,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(PHOTO),
        W::End,
        W::LocalGet(PHOTO),
        W::I32Const(1),
        W::I32Eq,
        W::LocalGet(INTERPRETATIONS),
        W::I32Const(1),
        W::I32Eq,
        W::I32And,
        W::LocalGet(MASK),
        W::I32And,
        W::LocalGet(1),
    ]);
    let node = Builtin::by_name("javax/imageio/metadata/IIOMetadataNode").unwrap();
    let node = l.builtin_instance(node);
    l.type_test(node, c);
    c.extend([
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(4),
        W::LocalSet(PHOTO),
        W::End,
        W::LocalGet(PHOTO),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(PHOTO),
        W::LocalSet(VALUE),
    ]);
    store(W::I32Const(262), 0, c);
    // SampleFormat is a vector. Its length is determined after merging all sections.
    c.extend([
        W::End,
        W::LocalGet(SAMPLE_FORMAT),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(COUNT),
    ]);
    for tag in [258, 277] {
        c.extend([
            W::LocalGet(DIR_REF),
            W::I32Const(tag),
            W::Call(find),
            W::LocalTee(FIELD_REF),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(FIELD_REF),
        ]);
        if tag == 258 {
            c.push(W::Call(virtual_call(FIELD, "getCount", "()I", l)?));
        } else {
            c.extend([
                W::I32Const(0),
                W::Call(virtual_call(FIELD, "getAsInt", "(I)I", l)?),
            ]);
        }
        c.extend([W::LocalSet(COUNT), W::End]);
    }
    c.extend([
        W::LocalGet(SAMPLE_FORMAT),
        W::LocalGet(COUNT),
        W::ArrayNew(chars),
        W::LocalSet(DATA),
    ]);
    store(W::I32Const(339), 3, c);
    c.push(W::End);
    let mut locals = vec![PAYLOAD; 10];
    locals.extend([ValType::I32; 9]);
    locals.extend([ValType::F32; 5]);
    locals.extend([PAYLOAD; 3]);
    locals.extend([ValType::I32; 2]);
    locals.extend([PAYLOAD; 3]);
    locals.extend([ValType::I32; 2]);
    Ok(locals)
}

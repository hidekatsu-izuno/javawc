//! Map TIFF tags onto ImageIO standard metadata sections. The IIOMetadata
//! superclass calls one hook per section and owns the standard root node.
use super::*;
use crate::wasm::bytecode::formatter::new_builder;
const ROOT: u32 = 1;
const CHILD: u32 = 2;
const ITEM: u32 = 3;
const TEMP: u32 = 4;
const VALUE: u32 = 5;
const INDEX: u32 = 6;
const SAMPLE: u32 = 7;
const FILL: u32 = 8;

pub(super) fn emit<R: Read + Seek>(
    section: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let node = Builtin::by_name("javax/imageio/metadata/IIOMetadataNode").unwrap();
    let (ty, init) = collections::constructor(class, node, "(Ljava/lang/String;)V", l)?;
    let append = virtual_call(
        node,
        "appendChild",
        "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
        l,
    )?;
    let attr = virtual_call(
        node,
        "setAttribute",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    let find = virtual_call(
        DIR,
        "getTIFFField",
        "(I)Ljavax/imageio/plugins/tiff/TIFFField;",
        l,
    )?;
    let int = virtual_call(FIELD, "getAsInt", "(I)I", l)?;
    let text = static_call(class, INT, "toString", "(I)Ljava/lang/String;", l)?;
    let fetch = |tag, c: &mut Vec<W<'static>>| {
        field(class, 7, 0, c);
        c.extend([
            W::I32Const(tag),
            W::Call(find),
            W::LocalTee(ITEM),
            W::RefIsNull,
        ]);
    };
    let scalar = |tag, default, c: &mut Vec<W<'static>>| {
        fetch(tag, c);
        c.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(default),
            W::Else,
            W::LocalGet(ITEM),
            W::I32Const(0),
            W::Call(int),
            W::End,
            W::LocalSet(VALUE),
        ]);
    };
    let add =
        |label: &str, key: &str, value: W<'static>, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(CHILD),
                literal(label, l),
                W::Call(init),
                W::LocalGet(CHILD),
                literal(key, l),
                value,
                W::Call(attr),
                W::LocalGet(ROOT),
                W::LocalGet(CHILD),
                W::Call(append),
                W::Drop,
            ]);
        };
    let put = |name: &str, value: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        add(name, "value", literal(value, l), l, c)
    };
    let when = |n, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(VALUE),
            W::I32Const(n),
            W::I32Eq,
            W::If(BlockType::Empty),
        ])
    };
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(ROOT),
        literal(section, l),
        W::Call(init),
    ]);
    match section {
        "Compression" => {
            scalar(259, 0, c);
            for (code, name) in [
                (1, "None"),
                (2, "CCITT RLE"),
                (3, "CCITT T.4"),
                (4, "CCITT T.6"),
                (5, "LZW"),
                (6, "Old JPEG"),
                (7, "JPEG"),
                (8, "ZLib"),
                (32773, "PackBits"),
                (32946, "Deflate"),
            ] {
                when(code, c);
                put("CompressionTypeName", name, l, c);
                put(
                    "Lossless",
                    if matches!(code, 6 | 7) {
                        "FALSE"
                    } else {
                        "TRUE"
                    },
                    l,
                    c,
                );
                c.push(W::End);
            }
            put("NumProgressiveScans", "1", l, c);
        }
        "Chroma" => {
            // The separated color model is CMY for three samples and CMYK otherwise.
            const CHANNEL_COUNT: u32 = SAMPLE;
            scalar(277, -1, c);
            when(-1, c);
            fetch(258, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(ITEM),
                W::Call(virtual_call(FIELD, "getCount", "()I", l)?),
                W::LocalSet(VALUE),
                W::End,
                W::End,
            ]);
            c.extend([W::LocalGet(VALUE), W::LocalSet(CHANNEL_COUNT)]);
            scalar(262, -1, c);
            for (code, name) in [
                "GRAY", "GRAY", "RGB", "RGB", "GRAY", "CMYK", "YCbCr", "Lab", "Lab",
            ]
            .into_iter()
            .enumerate()
            {
                when(code as i32, c);
                if name == "CMYK" {
                    c.extend([
                        W::LocalGet(CHANNEL_COUNT),
                        W::I32Const(3),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    add("ColorSpaceType", "name", literal("CMY", l), l, c);
                    c.push(W::Else);
                }
                add("ColorSpaceType", "name", literal(name, l), l, c);
                if name == "CMYK" {
                    c.push(W::End);
                }
                c.push(W::End);
            }
            when(-1, c);
            c.push(W::Else);
            when(0, c);
            put("BlackIsZero", "FALSE", l, c);
            c.push(W::Else);
            put("BlackIsZero", "TRUE", l, c);
            c.extend([W::End, W::End]);
            when(3, c);
            c.extend([W::I32Const(3), W::LocalSet(CHANNEL_COUNT), W::End]);
            c.extend([
                W::LocalGet(CHANNEL_COUNT),
                W::I32Const(0),
                W::I32GeS,
                W::If(BlockType::Empty),
                W::LocalGet(CHANNEL_COUNT),
                W::Call(text),
                W::LocalSet(TEMP),
            ]);
            add("NumChannels", "value", W::LocalGet(TEMP), l, c);
            c.push(W::End);
            // TIFF stores three consecutive 16-bit planes. Standard entries use RGB8.
            fetch(320, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(ITEM),
                W::Call(virtual_call(FIELD, "getCount", "()I", l)?),
                W::I32Const(3),
                W::I32DivU,
                W::LocalSet(VALUE),
                W::StructNewDefault(ty),
                W::LocalTee(CHILD),
                literal("Palette", l),
                W::Call(init),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(INDEX),
                W::LocalGet(VALUE),
                W::I32GeU,
                W::BrIf(1),
                W::StructNewDefault(ty),
                W::LocalTee(TEMP),
                literal("PaletteEntry", l),
                W::Call(init),
                W::LocalGet(TEMP),
                literal("index", l),
                W::LocalGet(INDEX),
                W::Call(text),
                W::Call(attr),
            ]);
            for (plane, key) in ["red", "green", "blue"].into_iter().enumerate() {
                c.extend([
                    W::LocalGet(TEMP),
                    literal(key, l),
                    W::LocalGet(ITEM),
                    W::LocalGet(INDEX),
                    W::I32Const(plane as i32),
                    W::LocalGet(VALUE),
                    W::I32Mul,
                    W::I32Add,
                    W::Call(int),
                    W::I32Const(257),
                    W::I32DivU,
                    W::Call(text),
                    W::Call(attr),
                ]);
            }
            c.extend([
                W::LocalGet(CHILD),
                W::LocalGet(TEMP),
                W::Call(append),
                W::Drop,
            ]);
            advance(INDEX, c);
            c.extend([
                W::LocalGet(ROOT),
                W::LocalGet(CHILD),
                W::Call(append),
                W::Drop,
                W::End,
            ]);
        }
        "Data" => {
            const INDEXED: u32 = 9;
            scalar(284, 1, c);
            when(2, c);
            put("PlanarConfiguration", "PlaneInterleaved", l, c);
            c.push(W::Else);
            put("PlanarConfiguration", "PixelInterleaved", l, c);
            c.push(W::End);
            scalar(262, -1, c);
            when(-1, c);
            c.push(W::Else);
            when(3, c);
            c.extend([W::I32Const(1), W::LocalSet(INDEXED)]);
            put("SampleFormat", "Index", l, c);
            c.push(W::Else);
            scalar(339, 1, c);
            for (n, s) in [(1, "UnsignedIntegral"), (2, "SignedIntegral"), (3, "Real")] {
                when(n, c);
                put("SampleFormat", s, l, c);
                c.push(W::End);
            }
            c.extend([W::End, W::End]);
            scalar(266, 1, c);
            c.extend([W::LocalGet(VALUE), W::LocalSet(FILL)]);
            fetch(258, c);
            c.push(W::If(BlockType::Empty));
            scalar(259, 1, c);
            // Synthesize the missing vector so fill order and palette expansion
            // apply to default values as well as explicit BitsPerSample.
            c.extend([
                W::LocalGet(VALUE),
                W::I32Const(6),
                W::I32Sub,
                W::I32Const(1),
                W::I32LeU,
            ]);
            for tag in [34665, 513] {
                fetch(tag, c);
                c.extend([W::I32Eqz, W::I32Or]);
            }
            c.push(W::If(BlockType::Empty));
            scalar(262, -1, c);
            c.extend([
                W::I32Const(8),
                W::LocalSet(SAMPLE),
                W::I32Const(1),
                W::I32Const(3),
                W::LocalGet(VALUE),
                W::I32Const(1),
                W::I32LeU,
                W::Select,
                W::LocalSet(VALUE),
                W::Else,
                W::I32Const(1),
                W::LocalTee(SAMPLE),
                W::LocalSet(VALUE),
                W::End,
                W::RefNull(NULL_REF),
                W::LocalSet(ITEM),
                W::Else,
                W::LocalGet(ITEM),
                W::Call(virtual_call(FIELD, "getCount", "()I", l)?),
                W::LocalSet(VALUE),
                W::End,
            ]);
            for key in ["BitsPerSample", "SampleMSB"] {
                new_builder(class, TEMP, l, c)?;
                c.extend([
                    W::Drop,
                    W::I32Const(0),
                    W::LocalSet(INDEX),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(INDEX),
                    W::LocalGet(VALUE),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(INDEX),
                    W::If(BlockType::Empty),
                    W::LocalGet(TEMP),
                    W::I32Const(32),
                    W::Call(virtual_call(
                        Builtin::StringBuilder,
                        "append",
                        "(C)Ljava/lang/StringBuilder;",
                        l,
                    )?),
                    W::Drop,
                    W::End,
                    W::LocalGet(ITEM),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(ITEM),
                    W::LocalGet(INDEX),
                    W::Call(int),
                    W::LocalSet(SAMPLE),
                    W::End,
                    W::LocalGet(TEMP),
                ]);
                if key == "SampleMSB" {
                    c.extend([
                        W::I32Const(7),
                        W::LocalGet(SAMPLE),
                        W::I32Const(1),
                        W::I32Sub,
                        W::LocalGet(SAMPLE),
                        W::I32Const(1),
                        W::I32Eq,
                        W::Select,
                        W::I32Const(0),
                        W::LocalGet(FILL),
                        W::I32Const(1),
                        W::I32Eq,
                        W::Select,
                    ]);
                } else {
                    c.push(W::LocalGet(SAMPLE));
                }
                c.extend([
                    W::Call(virtual_call(
                        Builtin::StringBuilder,
                        "append",
                        "(I)Ljava/lang/StringBuilder;",
                        l,
                    )?),
                    W::Drop,
                ]);
                advance(INDEX, c);
                c.extend([
                    W::LocalGet(TEMP),
                    W::Call(virtual_call(Builtin::StringBuilder, "toString", STRING, l)?),
                    W::LocalSet(TEMP),
                ]);
                c.extend([
                    W::LocalGet(INDEXED),
                    W::If(BlockType::Empty),
                    W::LocalGet(TEMP),
                    literal(" ", l),
                    W::LocalGet(TEMP),
                    literal(" ", l),
                    W::LocalGet(TEMP),
                    W::Call(l.concatenate_strings(5)),
                    W::LocalSet(TEMP),
                    W::End,
                ]);
                add(key, "value", W::LocalGet(TEMP), l, c);
            }
        }
        "Dimension" => {
            let pair = l.classes.load("[J")?;
            let rational = virtual_call(FIELD, "getAsRational", "(I)[J", l)?;
            let float = static_call(
                class,
                Builtin::Wrapper(Primitive::Float),
                "toString",
                "(F)Ljava/lang/String;",
                l,
            )?;
            let read = |slot, index, c: &mut Vec<W<'static>>| {
                c.extend([
                    W::LocalGet(slot),
                    cast(pair),
                    W::I32Const(index),
                    W::ArrayGet(pair),
                ])
            };
            let component = |slot, tag, c: &mut Vec<W<'static>>| {
                fetch(tag, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(ITEM),
                    W::I32Const(0),
                    W::Call(rational),
                    W::End,
                    W::LocalSet(slot),
                ]);
            };
            const X: u32 = 9;
            const Y: u32 = 10;
            scalar(296, 2, c);
            component(X, 282, c);
            component(Y, 283, c);
            c.extend([
                W::LocalGet(X),
                W::RefIsNull,
                W::LocalGet(Y),
                W::RefIsNull,
                W::I32Or,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            read(X, 1, c);
            c.push(W::F64ConvertI64S);
            read(Y, 0, c);
            c.extend([W::F64ConvertI64S, W::F64Mul, W::F32DemoteF64]);
            read(X, 0, c);
            read(Y, 1, c);
            c.extend([
                W::I64Mul,
                W::F32ConvertI64S,
                W::F32Div,
                W::Call(float),
                W::LocalSet(TEMP),
            ]);
            add("PixelAspectRatio", "value", W::LocalGet(TEMP), l, c);
            c.extend([
                W::End,
                W::LocalGet(VALUE),
                W::I32Const(1),
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
            for (slot, label) in [(X, "HorizontalPixelSize"), (Y, "VerticalPixelSize")] {
                c.extend([
                    W::LocalGet(slot),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::F64Const(25.4.into()),
                    W::F64Const(10.0.into()),
                    W::LocalGet(VALUE),
                    W::I32Const(2),
                    W::I32Eq,
                    W::Select,
                ]);
                read(slot, 1, c);
                c.extend([W::F64ConvertI64S, W::F64Mul]);
                read(slot, 0, c);
                c.extend([
                    W::F64ConvertI64S,
                    W::F64Div,
                    W::F32DemoteF64,
                    W::Call(float),
                    W::LocalSet(TEMP),
                ]);
                add(label, "value", W::LocalGet(TEMP), l, c);
                c.push(W::End);
            }
            // Pixel size uses any unit except NONE, but absolute positions
            // require a recognized physical unit (inch or centimeter).
            c.extend([
                W::End,
                W::LocalGet(VALUE),
                W::I32Const(2),
                W::I32Sub,
                W::I32Const(1),
                W::I32LeU,
                W::If(BlockType::Empty),
            ]);
            for (tag, label) in [(286, "HorizontalPosition"), (287, "VerticalPosition")] {
                component(X, tag, c);
                c.extend([
                    W::LocalGet(X),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                read(X, 0, c);
                c.push(W::F32ConvertI64S);
                read(X, 1, c);
                // The OpenJDK TIFF adapter uses 254 for inch-based positions.
                c.extend([
                    W::F32ConvertI64S,
                    W::F32Div,
                    W::F32Const(254.0.into()),
                    W::F32Const(10.0.into()),
                    W::LocalGet(VALUE),
                    W::I32Const(2),
                    W::I32Eq,
                    W::Select,
                    W::F32Mul,
                    W::Call(float),
                    W::LocalSet(TEMP),
                ]);
                add(label, "value", W::LocalGet(TEMP), l, c);
                c.push(W::End);
            }
            c.push(W::End);
            // Orientation zero is a present field with a null standard name.
            scalar(274, -1, c);
            when(0, c);
            add("ImageOrientation", "value", W::RefNull(NULL_REF), l, c);
            c.push(W::End);
            for (n, s) in [
                "Normal",
                "FlipH",
                "Rotate180",
                "FlipV",
                "FlipHRotate90",
                "Rotate270",
                "FlipVRotate90",
                "Rotate90",
            ]
            .into_iter()
            .enumerate()
            {
                when(n as i32 + 1, c);
                put("ImageOrientation", s, l, c);
                c.push(W::End);
            }
        }
        "Document" => {
            put("FormatVersion", "6.0", l, c);
            scalar(254, 0, c);
            for (bit, label) in [
                (4, "TransparencyMask"),
                (1, "ReducedResolution"),
                (2, "SinglePage"),
            ] {
                c.extend([
                    W::LocalGet(VALUE),
                    W::I32Const(bit),
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                put("SubimageInterpretation", label, l, c);
                c.push(W::Else);
            }
            c.extend([W::End, W::End, W::End]);
            fetch(306, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(ITEM),
                W::I32Const(0),
                W::Call(virtual_call(
                    FIELD,
                    "getAsString",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::LocalTee(TEMP),
                W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
                W::I32Const(19),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::StructNewDefault(ty),
                W::LocalTee(CHILD),
                literal("ImageCreationTime", l),
                W::Call(init),
            ]);
            let substring =
                virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
            for (key, start, end) in [
                ("year", 0, 4),
                ("month", 5, 7),
                ("day", 8, 10),
                ("hour", 11, 13),
                ("minute", 14, 16),
                ("second", 17, 19),
            ] {
                c.extend([
                    W::LocalGet(CHILD),
                    literal(key, l),
                    W::LocalGet(TEMP),
                    W::I32Const(start),
                    W::I32Const(end),
                    W::Call(substring),
                    W::Call(attr),
                ]);
            }
            c.extend([
                W::LocalGet(ROOT),
                W::LocalGet(CHILD),
                W::Call(append),
                W::Drop,
                W::End,
                W::End,
            ]);
        }
        "Transparency" => {
            fetch(338, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(INDEX),
                W::LocalGet(ITEM),
                W::Call(virtual_call(FIELD, "getCount", "()I", l)?),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(ITEM),
                W::LocalGet(INDEX),
                W::Call(int),
                W::LocalTee(VALUE),
                W::I32Const(1),
                W::I32Sub,
                W::I32Const(1),
                W::I32LeU,
                W::BrIf(1),
            ]);
            advance(INDEX, c);
            c.push(W::End);
            when(1, c);
            put("Alpha", "premultiplied", l, c);
            c.push(W::Else);
            when(2, c);
            put("Alpha", "nonpremultiplied", l, c);
            c.push(W::Else);
            put("Alpha", "none", l, c);
            c.extend([W::End, W::End]);
        }
        "Text" => {
            for tag in [269, 270, 271, 272, 285, 305, 315, 316, 333, 33432] {
                fetch(tag, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(ITEM),
                    W::I32Const(0),
                    W::Call(virtual_call(
                        FIELD,
                        "getAsString",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::LocalSet(TEMP),
                ]);
                add("TextEntry", "value", W::LocalGet(TEMP), l, c);
                c.extend([
                    W::LocalGet(CHILD),
                    literal("keyword", l),
                    W::LocalGet(ITEM),
                    W::Call(virtual_call(
                        FIELD,
                        "getTag",
                        "()Ljavax/imageio/plugins/tiff/TIFFTag;",
                        l,
                    )?),
                    W::Call(virtual_call(TAG, "getName", STRING, l)?),
                    W::Call(attr),
                    W::End,
                ]);
            }
            c.extend([
                W::LocalGet(ROOT),
                W::Call(virtual_call(node, "hasChildNodes", "()Z", l)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    c.push(W::LocalGet(ROOT));
    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ];
    if section == "Dimension" {
        locals.extend([PAYLOAD, PAYLOAD]);
    }
    if section == "Data" {
        locals.push(ValType::I32);
    }
    Ok(locals)
}

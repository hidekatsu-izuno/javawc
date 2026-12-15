//! Read the public DOM interfaces so callers may use their own DOM trees.
use super::*;
const FIELD: Builtin = Builtin::Desktop(TiffField);
const TOKENS: Builtin = Builtin::Collections(C::StringTokenizer);
const TAG_REF: u32 = 2;
const CHILD: u32 = 3;
const LIST: u32 = 4;
const ARRAY: u32 = 5;
const TEXT: u32 = 6;
const RESULT: u32 = 7;
const NUMBER: u32 = 8;
const KIND: u32 = 9;
const COUNT: u32 = 10;
const INDEX: u32 = 11;
const SLASH: u32 = 12;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let node = Builtin::by_name("org/w3c/dom/Node").unwrap();
    let attributes = Builtin::by_name("org/w3c/dom/NamedNodeMap").unwrap();
    let list = Builtin::by_name("org/w3c/dom/NodeList").unwrap();
    let name = virtual_call(node, "getNodeName", STRING, l)?;
    let attrs = virtual_call(node, "getAttributes", "()Lorg/w3c/dom/NamedNodeMap;", l)?;
    let get = virtual_call(
        attributes,
        "getNamedItem",
        "(Ljava/lang/String;)Lorg/w3c/dom/Node;",
        l,
    )?;
    let value = virtual_call(node, "getNodeValue", STRING, l)?;
    let attr = |key| [W::Call(attrs), key, W::Call(get), W::Call(value)];
    let int = static_call(class, INT, "parseInt", "(Ljava/lang/String;)I", l)?;
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject(l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(name),
        literal("TIFFField", l),
        W::Call(l.string_equals()),
        W::I32Eqz,
    ]);
    reject(l, c);
    c.push(W::LocalGet(1));
    c.extend(attr(literal("number", l)));
    c.extend([
        W::Call(int),
        W::LocalSet(NUMBER),
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(NUMBER),
        W::Call(virtual_call(
            SET,
            "getTag",
            "(I)Ljavax/imageio/plugins/tiff/TIFFTag;",
            l,
        )?),
        W::LocalSet(TAG_REF),
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            node,
            "getFirstChild",
            "()Lorg/w3c/dom/Node;",
            l,
        )?),
        W::LocalTee(CHILD),
        W::RefIsNull,
    ]);
    reject(l, c);
    c.extend([W::LocalGet(CHILD), W::Call(name), W::LocalSet(TEXT)]);
    for (i, (ty, _)) in TYPES.iter().enumerate() {
        let suffix = if *ty == "Undefined" { "" } else { "s" };
        c.extend([
            W::LocalGet(TEXT),
            literal(&format!("TIFF{ty}{suffix}"), l),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::I32Const(i as i32 + 1),
            W::LocalSet(KIND),
            W::End,
        ]);
    }
    check_type(KIND, l, c);
    let (tokens, init) =
        collections::constructor(class, TOKENS, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
    c.extend([
        W::LocalGet(KIND),
        W::I32Const(7),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::StructNewDefault(tokens),
        W::LocalTee(LIST),
        W::LocalGet(CHILD),
    ]);
    c.extend(attr(literal("value", l)));
    c.extend([
        literal(",", l),
        W::Call(init),
        W::LocalGet(LIST),
        W::Call(virtual_call(TOKENS, "countTokens", "()I", l)?),
        W::LocalSet(COUNT),
        W::Else,
        W::LocalGet(CHILD),
        W::Call(virtual_call(
            node,
            "getChildNodes",
            "()Lorg/w3c/dom/NodeList;",
            l,
        )?),
        W::LocalTee(LIST),
        W::Call(virtual_call(list, "getLength", "()I", l)?),
        W::LocalSet(COUNT),
        W::End,
    ]);
    c.extend([
        W::LocalGet(KIND),
        W::LocalGet(COUNT),
        W::Call(static_call(
            class,
            FIELD,
            "createArrayForType",
            "(II)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(ARRAY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(KIND),
        W::I32Const(7),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(LIST),
        W::Call(virtual_call(TOKENS, "nextToken", STRING, l)?),
        W::Else,
        W::LocalGet(LIST),
        W::LocalGet(INDEX),
        W::Call(virtual_call(list, "item", "(I)Lorg/w3c/dom/Node;", l)?),
    ]);
    c.extend(attr(literal("value", l)));
    c.extend([W::End, W::LocalSet(TEXT)]);
    let long = static_call(
        class,
        Builtin::Wrapper(Primitive::Long),
        "parseLong",
        "(Ljava/lang/String;)J",
        l,
    )?;
    for (i, desc) in ARRAYS.iter().enumerate() {
        let ty = l.classes.load(desc)?;
        c.extend([
            W::LocalGet(KIND),
            W::I32Const(i as i32 + 1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(ARRAY),
            cast(ty),
            W::LocalGet(INDEX),
            W::LocalGet(TEXT),
        ]);
        match i + 1 {
            2 => {}
            4 | 13 => c.push(W::Call(long)),
            5 | 10 => {
                let pair = l.classes.load(&desc[1..])?;
                let parse = if i == 4 { long } else { int };
                c.extend([
                    W::I32Const(47),
                    W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
                    W::LocalSet(SLASH),
                    W::LocalGet(TEXT),
                    W::I32Const(0),
                    W::LocalGet(SLASH),
                    W::Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(II)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(parse),
                    W::LocalGet(TEXT),
                    W::LocalGet(SLASH),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(parse),
                    W::ArrayNewFixed {
                        array_type_index: pair,
                        array_size: 2,
                    },
                ]);
            }
            11 => c.push(W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Float),
                "parseFloat",
                "(Ljava/lang/String;)F",
                l,
            )?)),
            12 => c.push(W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Double),
                "parseDouble",
                "(Ljava/lang/String;)D",
                l,
            )?)),
            _ => c.push(W::Call(int)),
        }
        c.extend([W::ArraySet(ty), W::End]);
    }
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let (tag, tag_init) = collections::constructor(class, TAG, "(Ljava/lang/String;II)V", l)?;
    let (field, field_init) = collections::constructor(
        class,
        FIELD,
        "(Ljavax/imageio/plugins/tiff/TIFFTag;IILjava/lang/Object;)V",
        l,
    )?;
    c.extend([
        W::LocalGet(TAG_REF),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(tag),
        W::LocalTee(TAG_REF),
        literal("UnknownTag", l),
        W::LocalGet(NUMBER),
        W::I32Const(1),
        W::LocalGet(KIND),
        W::I32Shl,
        W::Call(tag_init),
        W::End,
        W::StructNewDefault(field),
        W::LocalTee(RESULT),
        W::LocalGet(TAG_REF),
        W::LocalGet(KIND),
        W::LocalGet(COUNT),
        W::LocalGet(ARRAY),
        W::Call(field_init),
        W::LocalGet(RESULT),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

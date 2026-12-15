//! Materialize the native TIFF metadata tree in guest-owned IIOMetadataNodes.
use super::*;
use crate::wasm::bytecode::formatter::new_builder;

const FIELD: Builtin = Builtin::Desktop(TiffField);
const DIR: Builtin = Builtin::Desktop(TiffDirectory);
const ROOT: u32 = 1;
const TAG_REF: u32 = 2;
const DIRECTORY: u32 = 3;
const ITEMS: u32 = 4;
const BUCKET: u32 = 5;
const CHILD: u32 = 6;
const TEXT: u32 = 7;
const BUILDER: u32 = 8;
const INDEX: u32 = 9;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let node = Builtin::by_name("javax/imageio/metadata/IIOMetadataNode").unwrap();
    let (ty, init) = collections::constructor(class, node, "(Ljava/lang/String;)V", l)?;
    let attr = virtual_call(
        node,
        "setAttribute",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    let append = virtual_call(
        node,
        "appendChild",
        "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
        l,
    )?;
    let number = static_call(class, INT, "toString", "(I)Ljava/lang/String;", l)?;
    let name = virtual_call(TAG, "getName", STRING, l)?;
    let create = |slot, label| {
        [
            W::StructNewDefault(ty),
            W::LocalTee(slot),
            label,
            W::Call(init),
        ]
    };
    field(class, 0, 0, c);
    c.push(W::LocalSet(TAG_REF));
    field(class, 5, 0, c);
    c.extend([
        W::LocalTee(DIRECTORY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(create(ROOT, literal("TIFFIFD", l)));
    field(class, 4, 0, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(ROOT),
        literal("parentTagNumber", l),
    ]);
    field(class, 4, 0, c);
    c.extend([
        W::Call(number),
        W::Call(attr),
        W::End,
        W::LocalGet(ROOT),
        literal("parentTagName", l),
        W::LocalGet(TAG_REF),
        W::Call(name),
        W::Call(attr),
    ]);
    contents(class, attr, append, l, c)?;
    c.extend([W::LocalGet(ROOT), W::Return, W::End]);
    c.extend(create(ROOT, literal("TIFFField", l)));
    c.extend([W::LocalGet(ROOT), literal("number", l)]);
    field(class, 4, 0, c);
    c.extend([
        W::Call(number),
        W::Call(attr),
        W::LocalGet(ROOT),
        literal("name", l),
        W::LocalGet(TAG_REF),
        W::Call(name),
        W::Call(attr),
    ]);
    let value = virtual_call(FIELD, "getValueAsString", "(I)Ljava/lang/String;", l)?;
    field(class, 1, 0, c);
    c.extend([W::I32Const(7), W::I32Eq, W::If(BlockType::Empty)]);
    c.extend(create(BUCKET, literal("TIFFUndefined", l)));
    new_builder(class, BUILDER, l, c)?;
    c.push(W::Drop);
    start(c);
    field(class, 2, 0, c);
    c.extend([W::I32GeU, W::BrIf(1)]);
    separator(l, c)?;
    c.extend([W::LocalGet(0), W::LocalGet(INDEX), W::Call(value)]);
    append_text(l, c)?;
    end(c);
    finish(BUCKET, "value", attr, l, c)?;
    c.extend([W::Else, literal("TIFF", l)]);
    field(class, 1, 0, c);
    c.extend([
        W::Call(static_call(
            class,
            FIELD,
            "getTypeName",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEXT),
        W::StructNewDefault(ty),
        W::LocalTee(BUCKET),
        W::LocalGet(TEXT),
        literal("s", l),
        W::Call(l.concatenate_strings(2)),
        W::Call(init),
    ]);
    start(c);
    field(class, 2, 0, c);
    c.extend([W::I32GeU, W::BrIf(1)]);
    c.extend(create(CHILD, W::LocalGet(TEXT)));
    c.extend([
        W::LocalGet(CHILD),
        literal("value", l),
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::Call(value),
        W::Call(attr),
        W::LocalGet(TAG_REF),
        W::Call(virtual_call(TAG, "hasValueNames", "()Z", l)?),
        W::LocalGet(0),
        W::Call(virtual_call(FIELD, "isIntegral", "()Z", l)?),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(TAG_REF),
        W::LocalGet(0),
        W::LocalGet(INDEX),
        W::Call(virtual_call(FIELD, "getAsInt", "(I)I", l)?),
        W::Call(virtual_call(
            TAG,
            "getValueName",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(ITEMS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CHILD),
        literal("description", l),
        W::LocalGet(ITEMS),
        W::Call(attr),
        W::End,
        W::End,
        W::LocalGet(BUCKET),
        W::LocalGet(CHILD),
        W::Call(append),
        W::Drop,
    ]);
    end(c);
    c.extend([
        W::End,
        W::LocalGet(ROOT),
        W::LocalGet(BUCKET),
        W::Call(append),
        W::Drop,
        W::LocalGet(ROOT),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn start(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
}
fn end(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
fn append_text<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            Builtin::StringBuilder,
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            l,
        )?),
        W::Drop,
    ]);
    Ok(())
}
fn separator<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(INDEX),
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        literal(",", l),
    ]);
    append_text(l, c)?;
    c.extend([W::End, W::LocalGet(BUILDER)]);
    Ok(())
}
fn finish<R: Read + Seek>(
    target: u32,
    key: &str,
    attr: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(target),
        literal(key, l),
        W::LocalGet(BUILDER),
        W::Call(virtual_call(Builtin::StringBuilder, "toString", STRING, l)?),
        W::Call(attr),
    ]);
    Ok(())
}

fn contents<R: Read + Seek>(
    class: u32,
    attr: u32,
    append: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let sets = l.classes.load("[Ljavax/imageio/plugins/tiff/TIFFTagSet;")?;
    let fields = l.classes.load("[Ljavax/imageio/plugins/tiff/TIFFField;")?;
    for (array, get, desc) in [
        (
            sets,
            "getTagSets",
            "()[Ljavax/imageio/plugins/tiff/TIFFTagSet;",
        ),
        (
            fields,
            "getTIFFFields",
            "()[Ljavax/imageio/plugins/tiff/TIFFField;",
        ),
    ] {
        c.extend([
            W::LocalGet(DIRECTORY),
            W::Call(virtual_call(DIR, get, desc, l)?),
            W::LocalSet(ITEMS),
        ]);
        if array == sets {
            new_builder(class, BUILDER, l, c)?;
            c.push(W::Drop);
        }
        start(c);
        c.extend([
            W::LocalGet(ITEMS),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
        ]);
        if array == sets {
            separator(l, c)?;
        } else {
            c.push(W::LocalGet(ROOT));
        }
        c.extend([
            W::LocalGet(ITEMS),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
        ]);
        if array == sets {
            c.extend([
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                W::Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
            ]);
            append_text(l, c)?;
        } else {
            c.extend([
                W::Call(virtual_call(
                    FIELD,
                    "getAsNativeNode",
                    "()Lorg/w3c/dom/Node;",
                    l,
                )?),
                W::Call(append),
                W::Drop,
            ]);
        }
        end(c);
        if array == sets {
            finish(ROOT, "tagSets", attr, l, c)?;
        }
    }
    Ok(())
}

pub(super) const NATIVE: &str = "javax_imageio_tiff_image_1.0";

pub(super) fn tree<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let node = Builtin::by_name("javax/imageio/metadata/IIOMetadataNode").unwrap();
    let (ty, init) = collections::constructor(class, node, "(Ljava/lang/String;)V", l)?;
    let attr = virtual_call(
        node,
        "setAttribute",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    let append = virtual_call(
        node,
        "appendChild",
        "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
        l,
    )?;
    c.extend([
        literal("javax_imageio_1.0", l),
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(
            l.virtual_call(
                class,
                &crate::java::classfile::MethodRef {
                    class: "javax/imageio/metadata/IIOMetadata".into(),
                    name: "getStandardTree".into(),
                    descriptor: "()Ljavax/imageio/metadata/IIOMetadataNode;".into(),
                },
                false,
            )?
            .0,
        ),
        W::Return,
        W::End,
        literal(NATIVE, l),
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::I32Eqz,
    ]);
    reject(l, c);
    field(class, 7, 0, c);
    c.extend([
        W::LocalSet(DIRECTORY),
        W::StructNewDefault(ty),
        W::LocalTee(ROOT),
        literal("TIFFIFD", l),
        W::Call(init),
    ]);
    contents(class, attr, append, l, c)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(TAG_REF),
        literal(NATIVE, l),
        W::Call(init),
        W::LocalGet(TAG_REF),
        W::LocalGet(ROOT),
        W::Call(append),
        W::Drop,
        W::LocalGet(TAG_REF),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

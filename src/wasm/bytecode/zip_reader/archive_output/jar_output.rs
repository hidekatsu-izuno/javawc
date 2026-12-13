//! JAR-specific framing. Compression and the central directory belong to ZipOutputStream.
use super::*;

const JAR: Builtin = Builtin::ZipReader(Class::JarOutput);
const FIRST: u32 = HOST + FIELDS.len() as u32;
const OUTPUT: &str = "(Ljava/io/OutputStream;)V";
const PUT: &str = "(Ljava/util/zip/ZipEntry;)V";

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    manifest: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let zip = linker.classes.load_builtin(ARCHIVE);
    let init = construct(class, ARCHIVE, class, zip, OUTPUT, linker)?;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
    set(class, 0, FIRST, [W::I32Const(1)], code);
    if !manifest {
        return Ok(vec![]);
    }

    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word("man", linker)),
        code,
    );
    code.push(W::End);
    let entry = linker.builtin_instance(ENTRY);
    let buffer = linker.builtin_instance(Builtin::BufferedOutputStream);
    let new_entry = construct(class, ENTRY, entry, entry, "(Ljava/lang/String;)V", linker)?;
    let new_buffer = construct(
        class,
        Builtin::BufferedOutputStream,
        buffer,
        buffer,
        OUTPUT,
        linker,
    )?;
    code.extend([
        W::StructNewDefault(entry),
        W::LocalTee(3),
        W::Call(word("META-INF/MANIFEST.MF", linker)),
        W::Call(new_entry),
        W::LocalGet(0),
        W::LocalGet(3),
        W::Call(virtual_call(JAR, "putNextEntry", PUT, linker)?),
        W::StructNewDefault(buffer),
        W::LocalTee(3),
        W::LocalGet(0),
        W::Call(new_buffer),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::ZipReader(Class::Manifest),
            "write",
            OUTPUT,
            linker,
        )?),
        W::LocalGet(0),
        W::Call(virtual_call(ARCHIVE, "closeEntry", "()V", linker)?),
    ]);
    Ok(vec![PAYLOAD])
}

const EXTRA: u32 = 2;
const LENGTH: u32 = 3;
const OFFSET: u32 = 4;
const COPY: u32 = 5;

fn read16(bytes: u32, offset: i32, code: &mut Vec<W<'static>>) {
    for i in 0..2 {
        code.extend([
            W::LocalGet(EXTRA),
            cast(bytes),
            W::LocalGet(OFFSET),
            W::I32Const(offset + i),
            W::I32Add,
            W::ArrayGetU(bytes),
        ]);
    }
    code.extend([W::I32Const(8), W::I32Shl, W::I32Or]);
}

pub(super) fn put_entry<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, FIRST, 0, code);
    code.push(W::If(BlockType::Empty));
    nonnull(1, linker, code);
    // Follow the little-endian length of each extra field. A magic value
    // embedded in another field's payload is not a JAR marker.
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(ENTRY, "getExtra", "()[B", linker)?),
        W::LocalTee(EXTRA),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(EXTRA),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(LENGTH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OFFSET),
        W::I32Const(2),
        W::I32Add,
        W::LocalGet(LENGTH),
        W::I32GtU,
        W::BrIf(1),
    ]);
    read16(bytes, 0, code);
    code.extend([
        W::I32Const(0xcafe),
        W::I32Eq,
        W::BrIf(3),
        W::LocalGet(OFFSET),
        W::I32Const(4),
        W::I32Add,
        W::LocalGet(LENGTH),
        W::I32GtU,
        W::BrIf(1),
    ]);
    read16(bytes, 2, code);
    code.extend([
        W::LocalGet(OFFSET),
        W::I32Add,
        W::I32Const(4),
        W::I32Add,
        W::LocalSet(OFFSET),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(4),
        W::I32Add,
        W::ArrayNewDefault(bytes),
        W::LocalSet(COPY),
        W::LocalGet(LENGTH),
        W::If(BlockType::Empty),
        W::LocalGet(COPY),
        cast(bytes),
        W::I32Const(4),
        W::LocalGet(EXTRA),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::End,
    ]);
    for (i, byte) in [0xfe, 0xca].into_iter().enumerate() {
        code.extend([
            W::LocalGet(COPY),
            cast(bytes),
            W::I32Const(i as i32),
            W::I32Const(byte),
            W::ArraySet(bytes),
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(COPY),
        W::Call(virtual_call(ENTRY, "setExtra", "([B)V", linker)?),
        W::End,
    ]);
    set(class, 0, FIRST, [W::I32Const(0)], code);
    let parent = MethodRef {
        class: ARCHIVE.name().into(),
        name: "putNextEntry".into(),
        descriptor: PUT.into(),
    };
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.special_call(class, &parent, false)?.0),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

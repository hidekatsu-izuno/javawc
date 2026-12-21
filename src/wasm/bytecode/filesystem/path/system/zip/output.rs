//! Seekable ZipFS output, isolated from read-only streaming channels.
use super::*;
use crate::wasm::bytecode::nio;

const WRITER: Builtin = Builtin::NioPath(ZipWriteChannel);

pub(super) fn try_open<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    const FS: u32 = 4;
    const ARCH: u32 = 5;
    const NAME: u32 = 6;
    const TEMP: u32 = 7;
    const FLAGS: u32 = 8;
    const HANDLE: u32 = 9;
    let fs = l.builtin_instance(FILE);
    // Validate each option before choosing a channel. In particular a
    // nonstandard option must not accidentally open a read-only channel.
    let set = Builtin::Collections(collections::Class::Set);
    let iter = Builtin::Collections(collections::Class::Iterator);
    let opt = Builtin::NioPath(StandardOpenOption);
    let owner = l.classes.load_builtin(opt);
    c.extend([
        W::Call(l.initialize(owner)),
        W::LocalGet(2),
        W::Call(virtual_call(set, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(ARCH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ARCH),
        W::Call(virtual_call(iter, "hasNext", BOOL, l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ARCH),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(TEMP),
    ]);
    nonnull(TEMP, l, c);
    c.push(W::LocalGet(TEMP));
    l.type_test(owner, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    for (name, bit) in [
        ("WRITE", abi::FS_WRITE),
        ("APPEND", abi::FS_APPEND),
        ("CREATE", abi::FS_CREATE),
        ("CREATE_NEW", abi::FS_NEW),
        ("TRUNCATE_EXISTING", abi::FS_TRUNCATE),
    ] {
        c.extend([
            W::LocalGet(TEMP),
            W::GlobalGet(l.object_constant(opt, name).index),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(FLAGS),
            W::I32Const(bit),
            W::I32Or,
            W::LocalSet(FLAGS),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(FLAGS),
        W::I32Const(abi::FS_WRITE | abi::FS_APPEND),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    if l.classes.target_release() >= 13 {
        posix::initial(3, 10, l, c)?;
        c.extend([W::LocalGet(FLAGS), W::I32Or, W::LocalSet(FLAGS)]);
    }
    field(fs, ARCHIVE, FS, c);
    c.extend([
        W::LocalSet(ARCH),
        W::LocalGet(1),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::LocalSet(NAME),
    ]);
    field(l.builtin_instance(ZIP), zip_reader::ZIP_HANDLE, ARCH, c);
    c.push(W::RefAsNonNull);
    field(l.runtime_string(), 0, NAME, c);
    c.push(cast(l.classes.load("[C")?));
    field(fs, STORED, FS, c);
    c.extend([
        W::I32Const(abi::FS_STORED),
        W::I32Mul,
        W::LocalGet(FLAGS),
        W::I32Or,
        W::Call(l.import(Import::ZipFsOutput)),
        W::LocalSet(FLAGS),
        W::LocalSet(HANDLE),
    ]);
    edit::check_result(FLAGS, NAME, TEMP, l, c)?;
    c.extend([
        W::LocalGet(FS),
        W::LocalGet(HANDLE),
        W::StructNew(l.builtin_instance(WRITER)),
        W::Return,
        W::End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = l.builtin_instance(WRITER);
    field(ty, 1, 0, c);
    c.push(W::RefIsNull);
    if op == "isOpen" {
        c.push(W::I32Eqz);
        return Ok(vec![]);
    }
    c.push(W::If(BlockType::Empty));
    if op == "close" {
        c.push(W::Return);
    } else {
        throw(Builtin::IoException(io::Class::ClosedChannel), l, c);
    }
    c.push(W::End);
    match op {
        "close" => {
            let fs = l.builtin_instance(FILE);
            let zip = l.builtin_instance(ZIP);
            field(ty, 0, 0, c);
            c.push(W::LocalSet(1));
            check(1, l, c);
            field(fs, ARCHIVE, 1, c);
            c.push(W::LocalSet(2));
            field(zip, zip_reader::ZIP_HANDLE, 2, c);
            c.push(W::RefAsNonNull);
            field(ty, 1, 0, c);
            c.extend([
                W::RefAsNonNull,
                W::Call(l.import(Import::ZipFsFinish)),
                W::LocalSet(3),
                W::LocalGet(0),
                cast(ty),
                W::RefNull(RefType::EXTERNREF.heap_type),
                W::StructSet {
                    struct_type_index: ty,
                    field_index: 1,
                },
                W::LocalGet(3),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IOException, l, c);
            c.extend([
                W::End,
                W::LocalGet(2),
                cast(zip),
                W::LocalGet(3),
                W::StructSet {
                    struct_type_index: zip,
                    field_index: zip_reader::ZIP_COUNT,
                },
                W::LocalGet(1),
                cast(fs),
                W::RefNull(NULL_REF),
                W::StructSet {
                    struct_type_index: fs,
                    field_index: directory::INDEX,
                },
            ]);
            return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
        }
        "read" | "write" => {
            nonnull(1, l, c);
            let layout = nio::Layout::load(l)?;
            if op == "read" {
                layout.read_only(1, c);
                c.push(W::If(BlockType::Empty));
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(W::End);
            }
            field(ty, 1, 0, c);
            c.push(W::RefAsNonNull);
            layout.positioned_backing(1, c);
            layout.remaining(1, c);
            c.extend([
                W::I32Const(i32::from(op == "read")),
                W::Call(l.import(Import::ZipFsTransfer)),
                W::LocalTee(2),
                W::I32Const(-1),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IOException, l, c);
            c.extend([
                W::End,
                W::LocalGet(2),
                W::I32Const(0),
                W::I32GtS,
                W::If(BlockType::Empty),
            ]);
            layout.set(1, nio::POSITION, c, |c| {
                layout.get(1, nio::POSITION, c);
                c.extend([W::LocalGet(2), W::I32Add]);
            });
            c.extend([W::End, W::LocalGet(2)]);
            return Ok(vec![ValType::I32]);
        }
        "seek" | "position" | "size" => {
            field(ty, 1, 0, c);
            c.extend([
                W::RefAsNonNull,
                if op == "seek" {
                    W::LocalGet(1)
                } else {
                    W::I64Const(0)
                },
                W::I32Const(match op {
                    "seek" => abi::FS_SEEK,
                    "position" => abi::FS_POSITION,
                    _ => abi::FS_SIZE,
                }),
                W::Call(l.import(Import::ZipFsPosition)),
            ]);
            if op == "seek" {
                c.extend([W::I64Const(0), W::I64LtS, W::If(BlockType::Empty)]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.extend([W::End, W::LocalGet(0)]);
            }
        }
        _ => throw(Builtin::UnsupportedOperationException, l, c),
    }
    Ok(vec![])
}

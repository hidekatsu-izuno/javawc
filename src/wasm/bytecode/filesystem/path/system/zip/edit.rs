//! Mutation of a mounted ZIP. The guest only passes a member name and the
//! mount's own handle. The host resolves no member as a host filesystem path.
use super::*;

pub(super) fn change<R: Read + Seek>(
    op: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FS: u32 = 3;
    const ARCH: u32 = 4;
    const NAME: u32 = 5;
    const STATUS: u32 = 6;
    nonnull(1, l, c);
    let member = l.builtin_instance(MEMBER);
    let fs = l.builtin_instance(FILE);
    let zip = l.builtin_instance(ZIP);
    c.push(W::LocalGet(1));
    l.type_test(member, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ProviderMismatch), l, c);
    c.push(W::End);
    field(member, MOUNT, 1, c);
    c.push(W::LocalSet(FS));
    check(FS, l, c);
    field(fs, ARCHIVE, FS, c);
    c.extend([
        W::LocalSet(ARCH),
        W::LocalGet(1),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::LocalSet(NAME),
    ]);
    field(zip, zip_reader::ZIP_HANDLE, ARCH, c);
    c.push(W::RefAsNonNull);
    field(l.runtime_string(), 0, NAME, c);
    c.extend([cast(l.classes.load("[C")?), W::I32Const(op)]);
    let with_attrs = op != abi::FS_DELETE && l.classes.target_release() >= 13;
    if with_attrs {
        posix::initial(2, 7, l, c)?;
        c.push(W::I32Or);
    }
    c.extend([W::Call(l.import(Import::ZipFsChange)), W::LocalSet(STATUS)]);
    check_result(STATUS, NAME, ARCH, l, c)?;
    if op == abi::FS_DELETE && l.classes.target_release() >= 13 {
        posix::forget(FS, NAME, l, c)?;
    }
    c.extend([
        W::LocalGet(ARCH),
        cast(zip),
        W::LocalGet(STATUS),
        W::StructSet {
            struct_type_index: zip,
            field_index: zip_reader::ZIP_COUNT,
        },
        W::LocalGet(FS),
        cast(fs),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: fs,
            field_index: directory::INDEX,
        },
    ]);
    let mut locals = vec![PAYLOAD; if op == abi::FS_DELETE { 4 } else { 3 }];
    locals.push(ValType::I32);
    if with_attrs {
        locals.extend(posix::MODE_LOCALS);
    }
    Ok(locals)
}

pub(super) fn check_result<R: Read + Seek>(
    result: u32,
    name: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (status, kind) in [
        (abi::FS_READ_ONLY, Builtin::ReadOnlyFileSystemException),
        (abi::FS_MISSING, Builtin::IoException(io::Class::NoSuchFile)),
        (
            abi::FS_EXISTS,
            Builtin::IoException(io::Class::AlreadyExists),
        ),
        (
            abi::FS_NOT_EMPTY,
            Builtin::IoException(io::Class::DirectoryNotEmpty),
        ),
        (abi::FS_BAD_OPTIONS, Builtin::IllegalArgumentException),
        (abi::FS_IO, Builtin::IOException),
    ] {
        c.extend([
            W::LocalGet(result),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        if matches!(kind, Builtin::IoException(_)) {
            let (ty, init) = constructor(kind, "(Ljava/lang/String;)V", l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(temp),
                W::LocalGet(name),
                W::Call(init),
                W::LocalGet(temp),
                W::Throw(exceptions::TAG),
            ]);
        } else {
            throw(kind, l, c);
        }
        c.push(W::End);
    }
    Ok(())
}

pub(super) fn transfer<R: Read + Seek>(
    moving: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let member = l.builtin_instance(MEMBER);
    let fs = l.builtin_instance(FILE);
    let zip = l.builtin_instance(ZIP);
    const OPTIONS: u32 = 3;
    const FLAGS: u32 = 10;
    const INDEX: u32 = 11;
    const FROM: u32 = 12;
    const TO: u32 = 13;
    let paths = [(1, 4, 5, 6, FROM), (2, 7, 8, 9, TO)];
    for (path, mount, archive, name, _) in paths {
        nonnull(path, l, c);
        c.push(W::LocalGet(path));
        l.type_test(member, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw(Builtin::NioPath(ProviderMismatch), l, c);
        c.push(W::End);
        field(member, MOUNT, path, c);
        c.push(W::LocalSet(mount));
        check(mount, l, c);
        field(fs, ARCHIVE, mount, c);
        c.extend([
            W::LocalSet(archive),
            W::LocalGet(path),
            W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
            W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
            W::Call(virtual_call(PATH, "toString", STRING, l)?),
            W::LocalSet(name),
        ]);
    }
    nonnull(OPTIONS, l, c);
    let array = l.classes.load("[Ljava/nio/file/CopyOption;")?;
    let opt = Builtin::NioPath(StandardCopyOption);
    let owner = l.classes.load_builtin(opt);
    field(fs, STORED, 7, c);
    c.extend([
        W::I32Const(abi::FS_STORED),
        W::I32Mul,
        W::I32Const(if moving { abi::FS_MOVE } else { 0 }),
        W::I32Or,
        W::LocalSet(FLAGS),
        W::Call(l.initialize(owner)),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(OPTIONS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    for (key, mask) in [
        ("REPLACE_EXISTING", abi::FS_COPY_REPLACE),
        ("COPY_ATTRIBUTES", abi::FS_COPY_ATTRIBUTES),
    ] {
        c.extend([
            W::LocalGet(OPTIONS),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::GlobalGet(l.object_constant(opt, key).index),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(FLAGS),
            W::I32Const(mask),
            W::I32Or,
            W::LocalSet(FLAGS),
            W::End,
        ]);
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
    for (_, _, archive, name, _) in paths {
        field(zip, zip_reader::ZIP_HANDLE, archive, c);
        c.push(W::RefAsNonNull);
        field(l.runtime_string(), 0, name, c);
        c.push(cast(l.classes.load("[C")?));
    }
    c.extend([
        W::LocalGet(FLAGS),
        W::Call(l.import(Import::ZipFsCopy)),
        W::LocalSet(TO),
        W::LocalSet(FROM),
    ]);
    for (_, mount, archive, name, result) in paths.into_iter().rev() {
        check_result(result, name, archive, l, c)?;
        c.extend([
            W::LocalGet(archive),
            cast(zip),
            W::LocalGet(result),
            W::StructSet {
                struct_type_index: zip,
                field_index: zip_reader::ZIP_COUNT,
            },
            W::LocalGet(mount),
            cast(fs),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: fs,
                field_index: directory::INDEX,
            },
        ]);
    }
    if l.classes.target_release() >= 13 {
        posix::transfer(moving, l, c)?;
    }
    let mut locals = vec![PAYLOAD; 6];
    locals.extend([ValType::I32; 4]);
    Ok(locals)
}

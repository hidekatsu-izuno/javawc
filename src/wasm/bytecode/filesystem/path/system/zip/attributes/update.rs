//! Named and typed attribute writes share the same ZipFS update operation.
use super::*;
use crate::wasm::bytecode::filesystem::path::attributes::permissions_mask;
const MEMBER_PATH: u32 = 5;
const ARCHIVE_LOCAL: u32 = 6;
const NAME: u32 = 7;
const TEMPORARY: u32 = 8;
const MODIFIED: u32 = 9;
const MASK: u32 = 12;
const PERMS: u32 = 13;
const STATUS: u32 = 14;
const MOUNT_LOCAL: u32 = 15;

fn time<R: Read + Seek>(
    param: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = Builtin::NioPath(FileTime);
    c.extend([
        W::LocalGet(param),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(param),
    ]);
    let time = l.classes.load_builtin(ty);
    l.checked_cast(time, TEMPORARY, c);
    c.extend([
        W::Call(virtual_call(ty, "toMillis", "()J", l)?),
        W::LocalSet(MODIFIED + slot),
        W::LocalGet(MASK),
        W::I32Const(1 << slot),
        W::I32Or,
        W::LocalSet(MASK),
        W::End,
    ]);
    Ok(())
}

fn permissions<R: Read + Seek>(
    param: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(param, l, c);
    c.push(W::LocalGet(param));
    let ty = l
        .classes
        .load_builtin(Builtin::Collections(collections::Class::Set));
    l.checked_cast(ty, TEMPORARY, c);
    c.push(W::Drop);
    permissions_mask(param, NAME, TEMPORARY, PERMS, l, c)
}

fn named<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(2, l, c);
    let equals = l.string_equals();
    // ZipFileAttributeView recognizes these names but delegates no setter.
    // Only the typed owner and POSIX views actually change principals.
    if l.classes.target_release() >= 13 {
        for name in ["posix:owner", "posix:group", "owner:owner", "owner:group"] {
            c.extend([
                W::LocalGet(2),
                W::Call(concat::word(name, l)),
                W::Call(equals),
            ]);
            field(l.builtin_instance(FILE), posix::DEFAULTS, MOUNT_LOCAL, c);
            c.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::I32And,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
        }
    }
    c.push(W::Block(BlockType::Empty));
    for (slot, names) in [
        [
            "lastModifiedTime",
            "basic:lastModifiedTime",
            "zip:lastModifiedTime",
            "posix:lastModifiedTime",
        ],
        [
            "lastAccessTime",
            "basic:lastAccessTime",
            "zip:lastAccessTime",
            "posix:lastAccessTime",
        ],
        [
            "creationTime",
            "basic:creationTime",
            "zip:creationTime",
            "posix:creationTime",
        ],
        [
            "permissions",
            "basic:permissions",
            "zip:permissions",
            "posix:permissions",
        ],
    ]
    .into_iter()
    .enumerate()
    {
        if slot == 3 && l.classes.target_release() < 13 {
            break;
        }
        for (i, name) in names.into_iter().enumerate() {
            c.extend([
                W::LocalGet(2),
                W::Call(concat::word(name, l)),
                W::Call(equals),
            ]);
            if i == 3 {
                field(l.builtin_instance(FILE), posix::DEFAULTS, MOUNT_LOCAL, c);
                c.extend([W::RefIsNull, W::I32Eqz, W::I32And]);
            }
            if i != 0 {
                c.push(W::I32Or);
            }
        }
        c.push(W::If(BlockType::Empty));
        if slot == 3 {
            permissions(3, l, c)?;
        } else {
            time(3, slot as u32, l, c)?;
        }
        c.extend([W::Br(1), W::End]);
    }
    throw(Builtin::UnsupportedOperationException, l, c);
    c.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Operation,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let argc = match op {
        Operation::SetNamed => {
            nonnull(1, l, c);
            c.push(W::LocalGet(1));
            let path = l.builtin_instance(MEMBER);
            l.type_test(path, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            throw(Builtin::NioPath(ProviderMismatch), l, c);
            c.extend([W::End, W::LocalGet(1)]);
            5
        }
        Operation::SetTimes(view) | Operation::SetPermissions(view) => {
            field(l.builtin_instance(Builtin::NioPath(view)), 0, 0, c);
            if matches!(op, Operation::SetTimes(_)) {
                4
            } else {
                2
            }
        }
        _ => unreachable!(),
    };
    c.push(W::LocalSet(MEMBER_PATH));
    field(l.builtin_instance(MEMBER), MOUNT, MEMBER_PATH, c);
    c.push(W::LocalSet(MOUNT_LOCAL));
    check(MOUNT_LOCAL, l, c);
    field(l.builtin_instance(FILE), READ_ONLY, MOUNT_LOCAL, c);
    c.push(W::If(BlockType::Empty));
    throw(Builtin::ReadOnlyFileSystemException, l, c);
    c.extend([W::End, W::I32Const(-1), W::LocalSet(PERMS)]);
    match op {
        Operation::SetNamed => named(l, c)?,
        Operation::SetPermissions(_) => permissions(1, l, c)?,
        Operation::SetTimes(_) => {
            for i in 0..3 {
                time(i + 1, i, l, c)?;
            }
        }
        _ => unreachable!(),
    }
    field(l.builtin_instance(FILE), ARCHIVE, MOUNT_LOCAL, c);
    c.extend([
        W::LocalSet(ARCHIVE_LOCAL),
        W::LocalGet(MEMBER_PATH),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::LocalSet(NAME),
    ]);
    field(
        l.builtin_instance(ZIP),
        zip_reader::ZIP_HANDLE,
        ARCHIVE_LOCAL,
        c,
    );
    c.push(W::RefAsNonNull);
    field(l.runtime_string(), 0, NAME, c);
    c.extend([
        cast(l.classes.load("[C")?),
        W::LocalGet(MASK),
        W::LocalGet(MODIFIED),
        W::LocalGet(MODIFIED + 1),
        W::LocalGet(MODIFIED + 2),
        W::LocalGet(PERMS),
        W::Call(l.import(Import::ZipFsSet)),
        W::LocalSet(STATUS),
    ]);
    edit::check_result(STATUS, NAME, TEMPORARY, l, c)?;
    let mut locals = vec![PAYLOAD; MODIFIED as usize - argc];
    locals.extend([ValType::I64; 3]);
    locals.extend([ValType::I32; 3]);
    locals.push(PAYLOAD);
    Ok(locals)
}

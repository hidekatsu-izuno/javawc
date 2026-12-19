//! JRT metadata is derived from the same virtual path lookup as byte reads.
//! A view keeps the original arguments so a later read checks mount state.
use super::super::named::{DATA, EXTENDED};
use super::*;
use crate::wasm::bytecode::boxing::Primitive;

const BASIC: Builtin = Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes));
const STORE: Builtin = Builtin::NioPath(JrtStore);
const VIEW_TYPE: Builtin = Builtin::NioPath(JrtView);
const NAMES: [&str; 11] = [
    "size",
    "creationTime",
    "lastAccessTime",
    "lastModifiedTime",
    "isDirectory",
    "isRegularFile",
    "isSymbolicLink",
    "isOther",
    "fileKey",
    "compressedSize",
    "extension",
];

fn checked_path<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    let path = l.builtin_instance(PATH_TYPE);
    l.type_test(path, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ProviderMismatch), l, c);
    c.push(W::End);
}

fn query<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    static_call(Builtin::NioPath(Files), "readAttributes", QUERY, l)
}

fn basic_class<R: Read + Seek>(l: &mut Linker<R>) -> W<'static> {
    let attr = l.classes.load_builtin(BASIC);
    W::Call(l.class_mirror(attr).1)
}

fn followed<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        basic_class(l),
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load(basic::LINK_OPTIONS)?),
        W::Call(query(l)?),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::filesystem::path::system::zip) fn real_path<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    field(l.builtin_instance(PATH_TYPE), MOUNT, 0, c);
    c.extend([
        W::LocalGet(0),
        basic_class(l),
        W::LocalGet(1),
        W::Call(query(l)?),
        cast(l.builtin_instance(ATTR)),
        W::StructGet {
            struct_type_index: l.builtin_instance(ATTR),
            field_index: 2,
        },
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load("[Ljava/lang/String;")?),
        W::Call(virtual_call(
            Builtin::NioPath(FileSystem),
            "getPath",
            PATH_FACTORY,
            l,
        )?),
    ]);
    Ok(vec![])
}

pub(super) fn emit<R: Read + Seek>(
    op: Operation,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Operation::View => {
            checked_path(l, c);
            nonnull(2, l, c);
            let class = l.classes.load_builtin(basic::BASIC_VIEW);
            c.extend([
                W::LocalGet(2),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(1),
                W::LocalGet(3),
                W::StructNew(l.builtin_instance(VIEW_TYPE)),
                W::Else,
                NIL,
                W::End,
            ]);
        }
        Operation::ViewRead => {
            let view = l.builtin_instance(VIEW_TYPE);
            field(view, 0, 0, c);
            c.push(basic_class(l));
            field(view, 1, 0, c);
            c.push(W::Call(query(l)?));
        }
        Operation::Named(write) => return named(write, l, c),
        Operation::Stores => {
            let store = l.builtin_instance(STORE);
            collections::singleton_list(l, c, |c| c.push(W::StructNewDefault(store)))?;
        }
        Operation::Store => {
            checked_path(l, c);
            followed(l, c)?;
            c.extend([W::Drop, W::StructNewDefault(l.builtin_instance(STORE))]);
        }
        Operation::StoreView => {
            nonnull(1, l, c);
            c.push(NIL);
        }
        Operation::Supports(true) => {
            let class = l.classes.load_builtin(basic::BASIC_VIEW);
            c.extend([W::LocalGet(1), W::Call(l.class_mirror(class).1), W::RefEq]);
        }
        Operation::Supports(false) => {
            nonnull(1, l, c);
            for name in ["basic", "jrt"] {
                c.extend([
                    W::LocalGet(1),
                    W::Call(concat::word(name, l)),
                    W::Call(l.string_equals()),
                ]);
            }
            c.push(W::I32Or);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

const DOT: u32 = 10;

fn named<R: Read + Seek>(
    write: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    checked_path(l, c);
    nonnull(2, l, c);
    let starts = virtual_call(Builtin::String, "startsWith", "(Ljava/lang/String;)Z", l)?;
    let substring = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    // An explicit "basic:" also enables extension and compressedSize on JRT.
    c.push(W::Block(BlockType::Empty));
    for prefix in ["basic:", "jrt:"] {
        c.extend([
            W::LocalGet(2),
            W::Call(concat::word(prefix, l)),
            W::Call(starts),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::I32Const(prefix.len() as i32),
            W::Call(substring),
            W::LocalSet(2),
        ]);
        if !write {
            c.extend([W::I32Const(1), W::LocalSet(EXTENDED)]);
        }
        c.extend([W::Br(1), W::End]);
    }
    c.extend([
        W::LocalGet(2),
        W::I32Const(58),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([W::End, W::End]);
    if write {
        // OpenJDK rejects timestamp writes, but ignores writes to other known names.
        for name in NAMES {
            c.extend([
                W::LocalGet(2),
                W::Call(concat::word(name, l)),
                W::Call(l.string_equals()),
                W::If(BlockType::Empty),
            ]);
            if name.ends_with("Time") {
                c.extend([
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                ]);
                let time = l.builtin_instance(Builtin::NioPath(FileTime));
                l.type_test(time, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::ClassCastException, l, c);
                c.extend([W::End, W::End]);
                throw(Builtin::ReadOnlyFileSystemException, l, c);
            } else {
                c.push(W::Return);
            }
            c.push(W::End);
        }
        throw(Builtin::UnsupportedOperationException, l, c);
        return Ok(vec![]);
    }
    // Named reads follow links even for NOFOLLOW_LINKS, unlike typed reads.
    followed(l, c)?;
    c.push(W::LocalSet(DATA));
    named::collect(&NAMES, true, value, l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, I, I])
}

fn value<R: Read + Seek>(
    name: &'static str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let extended = matches!(name, "compressedSize" | "extension");
    if extended {
        c.extend([W::LocalGet(EXTENDED), W::If(BlockType::Result(PAYLOAD))]);
    }
    let primitive = match name {
        "extension" => {
            c.extend([
                W::LocalGet(DATA),
                W::Call(virtual_call(BASIC, "isRegularFile", BOOL, l)?),
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            let attr = l.builtin_instance(ATTR);
            let last = virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?;
            field(attr, 2, DATA, c);
            c.extend([W::I32Const(46), W::Call(last), W::LocalTee(DOT)]);
            field(attr, 2, DATA, c);
            c.extend([
                W::I32Const(47),
                W::Call(last),
                W::I32GtS,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            field(attr, 2, DATA, c);
            c.extend([
                W::LocalGet(DOT),
                W::I32Const(1),
                W::I32Add,
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Else,
                NIL,
                W::End,
                W::Else,
                NIL,
                W::End,
            ]);
            None
        }
        "compressedSize" => {
            c.push(W::I64Const(0));
            Some(Primitive::Long)
        }
        _ => {
            let (desc, prim) = match name {
                "fileKey" => ("()Ljava/lang/Object;", None),
                "size" => ("()J", Some(Primitive::Long)),
                "creationTime" | "lastAccessTime" | "lastModifiedTime" => (TIME, None),
                _ => (BOOL, Some(Primitive::Boolean)),
            };
            c.extend([
                W::LocalGet(DATA),
                W::Call(virtual_call(BASIC, name, desc, l)?),
            ]);
            prim
        }
    };
    if let Some(prim) = primitive {
        c.push(W::Call(static_call(
            Builtin::Wrapper(prim),
            "valueOf",
            &prim.factory_descriptor(),
            l,
        )?));
    }
    if extended {
        c.extend([W::Else, NIL, W::End]);
    }
    Ok(())
}

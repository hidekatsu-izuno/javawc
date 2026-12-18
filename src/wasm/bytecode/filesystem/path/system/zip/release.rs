//! Read the mount options before opening the file. An invalid option matters
//! only when the main manifest actually opts in to a multi-release view.
use super::*;
use crate::wasm::{
    archive_runtime::zip_file as abi,
    bytecode::{boxing::Primitive, language},
};

const ENV: Builtin = Builtin::Collections(collections::Class::Map);
const VERSION: Builtin = Builtin::Language(language::Class::RuntimeVersion);
const INT: Builtin = Builtin::Wrapper(Primitive::Int);

pub(super) fn option<R: Read + Seek>(
    value: u32,
    kind: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(ENV, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    c.extend([
        W::LocalGet(2),
        W::Call(concat::word("multi-release", l)),
        W::Call(get),
        W::LocalSet(value),
    ]);
    if l.classes.target_release() >= 17 {
        c.extend([
            W::LocalGet(2),
            W::Call(concat::word("releaseVersion", l)),
            W::LocalGet(value),
            W::Call(virtual_call(
                ENV,
                "getOrDefault",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalSet(value),
        ]);
    }
    c.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(value),
    ]);
    let string = l.runtime_string();
    l.type_test(string, c);
    c.extend([
        W::If(BlockType::Empty),
        W::I32Const(abi::RELEASE_STRING),
        W::LocalSet(kind),
        W::Else,
    ]);
    for (owner, method) in [(INT, "intValue"), (VERSION, "feature")] {
        c.push(W::LocalGet(value));
        let ty = l.classes.load_builtin(owner);
        l.type_test(ty, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::Call(virtual_call(owner, method, "()I", l)?),
            W::Call(static_call(INT, "toString", "(I)Ljava/lang/String;", l)?),
            W::LocalSet(value),
            W::I32Const(abi::RELEASE_INTEGER),
            W::LocalSet(kind),
            W::Else,
        ]);
    }
    c.extend([
        W::Call(concat::word("", l)),
        W::LocalSet(value),
        W::I32Const(abi::RELEASE_INVALID),
        W::LocalSet(kind),
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn apply<R: Read + Seek>(
    file: u32,
    value: u32,
    kind: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let zip = l.builtin_instance(ZIP);
    c.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(zip, zip_reader::ZIP_HANDLE, file, c);
    c.extend([
        W::RefAsNonNull,
        W::I32Const(i32::from(l.classes.target_release())),
        W::LocalGet(kind),
    ]);
    field(l.runtime_string(), 0, value, c);
    c.extend([
        cast(l.classes.load("[C")?),
        W::Call(l.import(Import::ZipFsRelease)),
        W::LocalTee(kind),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(file),
        W::Call(virtual_call(ZIP, "close", "()V", l)?),
    ]);
    for (status, error) in [
        (abi::RELEASE_NUMBER, Builtin::NumberFormatException),
        (abi::RELEASE_IO, Builtin::IOException),
    ] {
        c.extend([
            W::LocalGet(kind),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(error, l, c);
        c.push(W::End);
    }
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::End,
        W::LocalGet(file),
        cast(zip),
        W::LocalGet(kind),
        W::StructSet {
            struct_type_index: zip,
            field_index: zip_reader::ZIP_COUNT,
        },
        W::End,
    ]);
    Ok(())
}

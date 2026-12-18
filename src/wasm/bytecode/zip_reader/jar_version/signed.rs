//! Open a native JarFile stream with lazy entry verification.

use super::*;
use crate::wasm::archive_runtime::zip_file as abi;

pub(super) fn stream<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    file::stream_index(class, linker, code)?;
    code.extend([
        W::LocalTee(2),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    file::zip_handle(class, 0, code);
    code.push(W::LocalSet(3));
    set(class, 0, jar::SIGNING_HANDLE, [W::LocalGet(3)], code);
    code.extend([
        W::LocalGet(3),
        W::RefAsNonNull,
        W::LocalGet(2),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::JarFileVerifiedStream)),
        W::LocalSet(2),
        W::LocalSet(3),
    ]);
    for (status, kind, message) in [
        (
            abi::SIGNED_METADATA,
            Builtin::SecurityException,
            "cannot verify JAR signature block",
        ),
        (
            abi::SIGNED_MANIFEST,
            Builtin::SecurityException,
            "Invalid signature file digest for Manifest main attributes",
        ),
        (
            abi::SIGNED_ENTRY,
            Builtin::SecurityException,
            "invalid signed JAR entry digest",
        ),
        (
            abi::BAD_ENTRY,
            Builtin::ZipReader(Class::Error),
            "ZipFile invalid LOC header",
        ),
    ] {
        code.extend([
            W::LocalGet(2),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(kind),
            W::Call(word(message, linker)),
            code,
        );
        code.push(W::End);
    }
    let input = linker.builtin_instance(Builtin::ZipReader(Class::FileInput));
    code.extend([
        W::LocalGet(3),
        W::RefAsNonNull,
        W::RefNull(NULL_REF),
        W::StructNew(input),
        W::Return,
    ]);
    Ok(())
}

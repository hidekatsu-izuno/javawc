//! Verify signed entries in a sequential JAR stream.
use super::*;
use crate::wasm::archive_runtime::{Import, zip_file as abi};
use crate::wasm::bytecode::{crypto, documents::cast};
use wasm_encoder::{HeapType, RefType};

pub(super) const VERIFIER: u32 = VERIFY + 1;
pub(super) const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[B")?;
    field(class, VERIFY, 0, code);
    code.push(W::If(BlockType::Empty));
    set(
        class,
        0,
        VERIFIER,
        [
            W::LocalGet(bytes),
            cast(array),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::JarInputSigningStart)),
        ],
        code,
    );
    code.push(W::End);
    Ok(())
}

pub(super) fn begin<R: Read + Seek>(
    class: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = virtual_call(ZIP_ENTRY, "getName", "()Ljava/lang/String;", linker)?;
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(entry),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, VERIFIER, 0, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::RefAsNonNull,
        W::LocalGet(entry),
        W::Call(name),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::Call(linker.import(Import::JarInputSigningEntry)),
        W::LocalSet(3),
    ]);
    failure(3, linker, code);
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[B")?;
    let base = special(class, ZIP, "read", RANGE, linker)?;
    field(class, FIRST, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    field(class, input::CURRENT, 0, code);
    code.extend([
        W::LocalSet(5),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(base),
        W::LocalSet(4),
    ]);
    field(class, VERIFIER, 0, code);
    code.extend([
        W::LocalTee(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        W::RefAsNonNull,
        W::LocalGet(1),
        W::RefCastNullable(HeapType::Concrete(array)),
        W::LocalGet(2),
        W::LocalGet(4),
        W::Call(linker.import(Import::JarInputSigningUpdate)),
        W::LocalSet(8),
    ]);
    failure(8, linker, code);
    chains(linker, code)?;
    code.extend([W::End, W::LocalGet(4)]);
    Ok(vec![ValType::I32, PAYLOAD, EXTERN, PAYLOAD, ValType::I32])
}

fn chains<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let entry = linker.classes.load_builtin(JAR_ENTRY);
    let certificate = linker.builtin_instance(Builtin::Crypto(crypto::Class::CertificateImpl));
    let outer = linker.classes.load("[[Ljava/security/cert/Certificate;")?;
    let inner = linker.classes.load("[Ljava/security/cert/Certificate;")?;
    code.extend([
        W::LocalGet(4),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(5),
        W::RefTestNonNull(HeapType::Concrete(entry)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(outer),
        W::I32Const(0),
        W::ArrayNewDefault(inner),
        W::StructNewDefault(certificate),
        W::Call(linker.import(Import::JarInputSignerChains)),
        W::LocalTee(7),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        cast(entry),
        W::LocalGet(7),
        W::StructSet {
            struct_type_index: entry,
            field_index: jar::SIGNER_CHAINS,
        },
        W::End,
        W::End,
    ]);
    Ok(())
}

fn failure<R: Read + Seek>(status: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    for (value, detail) in [
        (abi::SIGNED_METADATA, "cannot verify JAR signature block"),
        (
            abi::SIGNED_MANIFEST,
            "Invalid signature file digest for Manifest main attributes",
        ),
        (abi::SIGNED_ENTRY, "invalid signed JAR entry digest"),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(value),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::SecurityException),
            W::Call(word(detail, linker)),
            code,
        );
        code.push(W::End);
    }
}

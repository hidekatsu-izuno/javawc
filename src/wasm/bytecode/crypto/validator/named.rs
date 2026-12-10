//! Marshalling for PKIX trust anchors identified by a name and public key.

use super::*;

pub(super) const ANCHORS_LOCAL: u32 = 17;
pub(super) const ARRAY: &str = "[Ljavawc/internal/PkixNamedAnchor;";
pub(in crate::wasm::bytecode::crypto) const FIELDS: &[ValType] = &[EXTERN, EXTERN, PAYLOAD];

pub(super) fn append<R: Read + Seek>(
    array: u32,
    index: u32,
    anchor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const NAME: u32 = 18;
    const KEY: u32 = 19;
    const NATIVE_KEY: u32 = 20;
    let ca = virtual_call(
        ANCHOR,
        "getCA",
        "()Ljavax/security/auth/x500/X500Principal;",
        linker,
    )?;
    let public_key = virtual_call(
        ANCHOR,
        "getCAPublicKey",
        "()Ljava/security/PublicKey;",
        linker,
    )?;
    let encoded = virtual_call(Builtin::Crypto(Class::Key), "getEncoded", "()[B", linker)?;
    let principal = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::X500Principal));
    let pkey = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::PublicKeyImpl));
    let record = instance(Class::PkixNamedAnchor, linker);
    code.extend([
        W::LocalGet(anchor),
        W::Call(ca),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(anchor),
        W::Call(public_key),
        W::LocalTee(KEY),
        W::RefTestNonNull(HeapType::Concrete(pkey)),
        W::LocalSet(NATIVE_KEY),
        W::LocalGet(ANCHORS_LOCAL),
        cast(array),
        W::LocalGet(index),
    ]);
    field(principal, 0, NAME, code);
    code.extend([W::LocalGet(NATIVE_KEY), W::If(BlockType::Result(EXTERN))]);
    field(pkey, 0, KEY, code);
    code.extend([
        W::Else,
        W::RefNull(HeapType::EXTERN),
        W::End,
        W::LocalGet(NATIVE_KEY),
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(KEY),
        W::Call(encoded),
        W::End,
        W::StructNew(record),
        W::ArraySet(array),
        W::End,
    ]);
    Ok(())
}

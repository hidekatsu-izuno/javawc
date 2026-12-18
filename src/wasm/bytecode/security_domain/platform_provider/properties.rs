//! Security properties scoped to the current Java runtime.

use super::*;
use crate::wasm::bytecode::documents::nonnull;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PROPERTIES: Builtin = Builtin::Collections(Collection::Properties);
    let field = linker.object_constant(LOOKUP, "securityProperties").index;
    nonnull(0, linker, code);
    if set {
        nonnull(1, linker, code);
        let (properties, init) = collections::constructor(class, PROPERTIES, "()V", linker)?;
        let put = virtual_call(
            PROPERTIES,
            "setProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
            linker,
        )?;
        code.extend([
            W::GlobalGet(field),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(properties),
            W::LocalTee(2),
            W::Call(init),
            W::LocalGet(2),
            W::GlobalSet(field),
            W::End,
            W::GlobalGet(field),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(put),
            W::Drop,
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let get = virtual_call(
        PROPERTIES,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let trim = virtual_call(Builtin::String, "trim", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::GlobalGet(field),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::GlobalGet(field),
        W::LocalGet(0),
        W::Call(get),
        W::End,
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for (property, value) in [
        super::super::KEY_MANAGER_ALGORITHM,
        super::super::TRUST_MANAGER_ALGORITHM,
        ("keystore.type.compat", "true"),
        ("jdk.sasl.disabledMechanisms", ""),
        (
            super::super::KEY_STORE_TYPE_PROPERTY,
            if linker.classes.target_release() == 8 {
                "jks"
            } else {
                "pkcs12"
            },
        ),
    ] {
        code.extend([
            W::LocalGet(0),
            W::Call(word(property, linker)),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
            W::Call(word(value, linker)),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
        W::Call(trim),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode) fn defaulted<R: Read + Seek>(
    class: u32,
    property: &str,
    fallback: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get = static_call(
        class,
        LOOKUP,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::Call(word(property, linker)),
        W::Call(get),
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(fallback, linker)),
        W::Else,
        W::LocalGet(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

//! Load a Java domain keystore through mounted, named PKCS#12 stores.

use super::*;
use crate::wasm::bytecode::{collections, documents::virtual_call, http, instant::static_call};

const PARAMETER: u32 = 1;
const TEXT: u32 = 2;
const PLAN: u32 = 3;
const NAMES: u32 = 4;
const ERROR: u32 = 5;
const INDEX: u32 = 6;
const NAME: u32 = 7;
const PROTECTIONS: u32 = 8;
const SUPPLIED: u32 = 9;
const PASSWORD: u32 = 10;

pub(super) const LOAD_ARGUMENT: &str =
    "This keystore must be loaded using a DomainLoadStoreParameter";
pub(super) const STORE_ARGUMENT: &str =
    "This keystore must be stored using a DomainLoadStoreParameter";

pub(super) fn is_domain<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equal = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    field(class, 1, 0, code);
    code.extend([literal("DKS", linker), W::Call(equal)]);
    Ok(())
}

pub(super) fn load<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let domain_parameter = instance(DomainLoadStoreParameter, linker);
    code.extend([
        W::LocalGet(PARAMETER),
        W::RefTestNonNull(HeapType::Concrete(domain_parameter)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        literal(LOAD_ARGUMENT, linker),
        code,
    );
    code.push(W::End);
    let uri_string = virtual_call(Builtin::Http(http::Class::Uri), "toString", STRING, linker)?;
    let default_type = static_call(
        class,
        Builtin::Crypto(KeyStore),
        "getDefaultType",
        STRING,
        linker,
    )?;
    let release = i32::from(linker.classes.target_release());
    field(
        domain_parameter,
        super::domain_parameter::CONFIGURATION,
        PARAMETER,
        code,
    );
    code.extend([W::Call(uri_string), W::LocalSet(TEXT)]);
    text(TEXT, linker, code)?;
    code.extend([W::Call(default_type), W::LocalSet(TEXT)]);
    text(TEXT, linker, code)?;
    code.push(W::I32Const(release));
    array_template("[C", linker, code)?;
    array_template("[Ljava/lang/String;", linker, code)?;
    code.extend([
        W::StructNewDefault(linker.runtime_string()),
        W::Call(linker.import(Import::KeyStoreDomainPlan)),
        W::LocalSet(ERROR),
        W::LocalSet(NAMES),
        W::LocalSet(PLAN),
    ]);
    throw_error(linker, code)?;
    field(
        domain_parameter,
        super::domain_parameter::PROTECTIONS,
        PARAMETER,
        code,
    );
    code.push(W::LocalSet(PROTECTIONS));

    let array_type = linker.classes.load("[Ljava/lang/String;")?;
    let map = Builtin::Collections(collections::Class::Map);
    let contains = virtual_call(map, "containsKey", "(Ljava/lang/Object;)Z", linker)?;
    let get = virtual_call(map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
    let protection = Builtin::Crypto(PasswordProtection);
    let password_shape = linker.classes.load_builtin(protection);
    let password = virtual_call(protection, "getPassword", "()[C", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(NAMES),
        cast(array_type),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NAMES),
        cast(array_type),
        W::LocalGet(INDEX),
        W::ArrayGet(array_type),
        W::LocalSet(NAME),
        W::LocalGet(PROTECTIONS),
        W::LocalGet(NAME),
        W::Call(contains),
        W::LocalTee(SUPPLIED),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(PROTECTIONS),
        W::LocalGet(NAME),
        W::Call(get),
        W::LocalSet(PASSWORD),
    ]);
    nonnull(PASSWORD, linker, code);
    code.extend([
        W::LocalGet(PASSWORD),
        W::RefTestNonNull(HeapType::Concrete(password_shape)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal(
            "protection must be PasswordProtection or CallbackHandlerProtection",
            linker,
        ),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(PASSWORD),
        W::Call(password),
        W::Else,
        NULL.clone(),
        W::End,
        W::LocalSet(PASSWORD),
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::I32Const(release),
        W::LocalGet(SUPPLIED),
        W::LocalGet(PASSWORD),
        W::RefCastNullable(ARRAY),
    ]);
    array_template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::KeyStoreDomainMember)),
        W::LocalSet(ERROR),
    ]);
    throw_error(linker, code)?;
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    native(class, code);
    code.extend([
        W::LocalGet(PLAN),
        W::RefAsNonNull,
        W::Call(linker.import(Import::KeyStoreDomainFinish)),
    ]);
    Ok(vec![
        PAYLOAD,
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn throw_error<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(ERROR),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::LocalGet(ERROR),
        code,
    );
    code.push(W::End);
    Ok(())
}

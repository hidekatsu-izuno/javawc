//! Validate a complete peer-provided chain before looking for missing issuers.

use super::*;

const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const VALIDATOR: Builtin = Builtin::Crypto(Class::CertPathValidatorSpi);

pub(in super::super) const NEEDS_BUILDER: i32 = 0;
pub(super) const TRUSTED_LEAF: i32 = 1;
const VALID_PATH: i32 = 2;

pub(super) struct Locals {
    pub chain: u32,
    pub parameters: u32,
    pub path: u32,
    pub index: u32,
    pub certificate: u32,
    pub failure: u32,
}

pub(super) fn validate<R: Read + Seek>(
    class: u32,
    array: u32,
    locals: Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let Locals {
        chain,
        parameters,
        path,
        index,
        certificate,
        failure,
    } = locals;
    let (list, init) = collections::constructor(class, ARRAY_LIST, "()V", linker)?;
    let contains = virtual_call(SET, "contains", "(Ljava/lang/Object;)Z", linker)?;
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(path),
        W::Call(init),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(chain),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(chain),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(certificate),
    ]);
    field(class, ISSUER_FIELD, 0, code);
    code.extend([
        W::LocalGet(certificate),
        W::Call(contains),
        W::BrIf(1),
        W::LocalGet(path),
        W::LocalGet(certificate),
        W::Call(add),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(index),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(TRUSTED_LEAF),
        W::Else,
        W::Block(BlockType::Result(ValType::I32)),
    ]);
    exceptions::open_catch(code);
    let validate = virtual_call(
        VALIDATOR,
        "engineValidate",
        "(Ljava/security/cert/CertPath;Ljava/security/cert/CertPathParameters;)Ljava/security/cert/CertPathValidatorResult;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(instance(Class::PkixValidatorSpi, linker)),
        literal("X.509", linker),
        W::LocalGet(path),
        W::StructNew(instance(Class::X509CertPath, linker)),
        W::LocalGet(parameters),
        W::Call(validate),
        W::Drop,
        W::I32Const(VALID_PATH),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(failure));
    let checked = linker
        .classes
        .load_builtin(Builtin::Crypto(Class::SecurityException));
    linker.type_test(checked, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(NEEDS_BUILDER),
        W::End,
        W::End,
    ]);
    Ok(())
}

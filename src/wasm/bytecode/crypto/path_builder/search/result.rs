//! Reconstruct the Java path from the host indices and validate it with PKIX.

use crate::wasm::bytecode::{concat::word, instant::static_call};

use super::*;

const SPI: Builtin = Builtin::Crypto(Class::CertPathValidatorSpi);
const VALIDATE: &str = "(Ljava/security/cert/CertPath;Ljava/security/cert/CertPathParameters;)Ljava/security/cert/CertPathValidatorResult;";
const SET_ANCHORS: &str = "(Ljava/util/Set;)V";

pub(super) fn try_path<R: Read + Seek>(
    caller: u32,
    arrays: &Arrays,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    reconstruct(arrays, linker, code)?;
    let clone = virtual_call(PARAMS, "clone", GET_OBJECT, linker)?;
    let singleton = static_call(
        caller,
        Builtin::Collections(Collection::Collections),
        "singleton",
        "(Ljava/lang/Object;)Ljava/util/Set;",
        linker,
    )?;
    let set_anchors = virtual_call(PARAMS, "setTrustAnchors", SET_ANCHORS, linker)?;
    let validate = virtual_call(SPI, "engineValidate", VALIDATE, linker)?;
    let validation_result = instance(Class::PkixValidatorResult, linker);
    let failed_validation = linker.exception(Builtin::Crypto(Class::CertPathValidatorError));
    let validation_spi = instance(Class::PkixValidatorSpi, linker);
    code.extend([
        W::LocalGet(PARAMETERS),
        W::Call(clone),
        W::LocalTee(VALIDATION_PARAMETERS),
        W::LocalGet(CHOSEN_ANCHOR),
        W::Call(singleton),
        W::Call(set_anchors),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(validation_spi),
        W::LocalGet(PATH_VALUE),
        W::LocalGet(VALIDATION_PARAMETERS),
        W::Call(validate),
        W::LocalSet(VALIDATED),
    ]);
    for slot in 0..3 {
        field(validation_result, slot, VALIDATED, code);
    }
    code.extend([
        W::LocalGet(PATH_VALUE),
        W::StructNew(instance(Class::PkixBuilderResult, linker)),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(failed_validation)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

fn reconstruct<R: Read + Seek>(
    arrays: &Arrays,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(ANCHORS),
        cast(arrays.anchors),
        W::LocalGet(INDICES),
        cast(arrays.indexes),
        W::I32Const(0),
        W::ArrayGet(arrays.indexes),
        W::ArrayGet(arrays.anchors),
        W::LocalSet(CHOSEN_ANCHOR),
        W::LocalGet(INDICES),
        cast(arrays.indexes),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayNewDefault(arrays.certificates),
        W::LocalSet(PATH_CERTIFICATES),
        W::I32Const(1),
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PATH_CERTIFICATES),
        cast(arrays.certificates),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(INDICES),
        cast(arrays.indexes),
        W::LocalGet(POSITION),
        W::ArrayGet(arrays.indexes),
        W::LocalTee(INDEX),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(TARGETS),
        cast(arrays.certificates),
        W::LocalGet(TARGET_INDEX),
        W::ArrayGet(arrays.certificates),
        W::Else,
        W::LocalGet(CANDIDATES),
        cast(arrays.certificates),
        W::LocalGet(INDEX),
        W::ArrayGet(arrays.certificates),
        W::End,
        W::ArraySet(arrays.certificates),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
        W::Call(word("X.509", linker)),
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.extend([W::LocalGet(PATH_CERTIFICATES), cast(arrays.certificates)]);
        Ok(())
    })?;
    code.extend([
        W::StructNew(instance(Class::X509CertPath, linker)),
        W::LocalSet(PATH_VALUE),
    ]);
    Ok(())
}

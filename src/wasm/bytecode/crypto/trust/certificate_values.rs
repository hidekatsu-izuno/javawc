//! Type, equality and cached hash behavior of application Certificate subclasses.

use super::*;
use crate::wasm::bytecode::{documents::virtual_call, instant::static_call, streams};

const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const CERT: Builtin = Builtin::Crypto(Certificate);
const TYPE: u32 = 0;
const HASH: u32 = 1;

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    name: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let state = instance(CertificateState, linker);
    set_field(
        class,
        0,
        [
            name,
            W::I32Const(-1),
            W::StructNew(state),
            W::ExternConvertAny,
        ],
        code,
    );
}

pub(super) fn certificate_type<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let state = instance(CertificateState, linker);
    code.extend([
        W::AnyConvertExtern,
        cast(state),
        W::StructGet {
            struct_type_index: state,
            field_index: TYPE,
        },
    ]);
}

pub(super) fn equal<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FAILURE: u32 = 2;
    let base = linker.builtin_instance(CERT);
    let native = instance(CertificateImpl, linker);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(base)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for object in [0, 1] {
        code.extend([
            W::LocalGet(object),
            W::RefTestNonNull(HeapType::Concrete(native)),
        ]);
    }
    code.extend([W::I32And, W::If(BlockType::Empty)]);
    for object in [0, 1] {
        field(native, 0, object, code);
        code.push(W::RefAsNonNull);
    }
    code.extend([
        W::Call(linker.import(Import::CertificateCompare)),
        W::Return,
        W::End,
    ]);

    let encoded = virtual_call(CERT, "getEncoded", "()[B", linker)?;
    let equal = static_call(caller, ARRAYS, "equals", "([B[B)Z", linker)?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(encoded),
        W::LocalGet(1),
        W::Call(encoded),
        W::Call(equal),
        W::Return,
    ]);
    exceptions::close_catch(code);
    catch_encoding_failure(FAILURE, linker, code);
    Ok(vec![PAYLOAD])
}

pub(super) fn hash<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STATE: u32 = 1;
    const VALUE: u32 = 2;
    const FAILURE: u32 = 3;
    let state = instance(CertificateState, linker);
    let encoded = virtual_call(CERT, "getEncoded", "()[B", linker)?;
    let hash = static_call(caller, ARRAYS, "hashCode", "([B)I", linker)?;
    field(caller, 0, 0, code);
    code.extend([
        W::AnyConvertExtern,
        cast(state),
        W::LocalTee(STATE),
        cast(state),
        W::StructGet {
            struct_type_index: state,
            field_index: HASH,
        },
        W::LocalTee(VALUE),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::Block(BlockType::Result(ValType::I32)),
    ]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(encoded), W::Call(hash), W::Br(2)]);
    exceptions::close_catch(code);
    catch_encoding_failure(FAILURE, linker, code);
    code.extend([
        W::End,
        W::LocalSet(VALUE),
        W::LocalGet(STATE),
        cast(state),
        W::LocalGet(VALUE),
        W::StructSet {
            struct_type_index: state,
            field_index: HASH,
        },
        W::LocalGet(VALUE),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn catch_encoding_failure<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let failure = instance(CertificateException, linker);
    code.extend([
        W::LocalTee(local),
        W::RefTestNonNull(HeapType::Concrete(failure)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(0),
    ]);
}

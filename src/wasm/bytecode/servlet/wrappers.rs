//! Match a wrapped object or class through the Servlet wrapper chain.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

use super::{
    Class,
    emit::{get, virtual_method},
};

const MATCH_CLASS: &str = "(Ljava/lang/Class;)Z";

pub(super) fn is_wrapper_for<R: Read + Seek>(
    class: u32,
    by_type: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARGUMENT: u32 = 1;
    const WRAPPED: u32 = 2;
    let (wrapper, api, object_descriptor) =
        if linker.classes.builtin(class) == Some(Builtin::Servlet(Class::RequestWrapper)) {
            (
                Class::RequestWrapper,
                Class::Request,
                "(Ljakarta/servlet/ServletRequest;)Z",
            )
        } else {
            (
                Class::ResponseWrapper,
                Class::Response,
                "(Ljakarta/servlet/ServletResponse;)Z",
            )
        };

    if by_type {
        let interface = linker.classes.load_builtin(Builtin::Servlet(api));
        let mirror = linker.class_mirror(interface).1;
        let assignable = virtual_call(Builtin::Class, "isAssignableFrom", MATCH_CLASS, linker)?;
        let instance = virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            linker,
        )?;
        code.extend([
            W::Call(mirror),
            W::LocalGet(ARGUMENT),
            W::Call(assignable),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.extend([W::End, W::LocalGet(ARGUMENT)]);
        code.extend(get(class, 0, 0));
        code.extend([W::LocalTee(WRAPPED), W::Call(instance)]);
    } else {
        code.extend(get(class, 0, 0));
        code.extend([W::LocalTee(WRAPPED), W::LocalGet(ARGUMENT), W::RefEq]);
    }
    let recursive = virtual_method(
        class,
        wrapper,
        "isWrapperFor",
        if by_type {
            MATCH_CLASS
        } else {
            object_descriptor
        },
        linker,
    )?;
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(WRAPPED),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(WRAPPED),
        W::LocalGet(ARGUMENT),
        W::Call(recursive),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

//! Resolve and check reference types in the declaring class's loader.

use super::*;
use crate::wasm::bytecode::instant::static_call;

const FOR_NAME: &str = "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;";
const GET_LOADER: &str = "()Ljava/lang/ClassLoader;";

pub(super) const CLASSES: u32 = 3;

pub(super) fn check_arguments<R: Read + Seek>(
    method: u32,
    accessor: Option<Call>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARGUMENTS: u32 = 2;
    const INDEX: u32 = 4;
    const PARAMETER: u32 = 5;
    const ARGUMENT: u32 = 6;
    let storage = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let primitive = documents::virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
    let instance = documents::virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    documents::field(method, PARAMETERS, 0, code);
    code.push(W::LocalSet(CLASSES));
    if let Some(call) = accessor {
        code.extend([
            W::LocalGet(ARGUMENTS),
            W::LocalGet(CLASSES),
            W::RefCastNonNull(HeapType::Concrete(storage)),
            W::ArrayLen,
            W::Call(linker.reflect_helper(InvokeHelper::ExecutableArity(call))),
        ]);
    }
    code.extend([
        W::LocalGet(ARGUMENTS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CLASSES),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::ArrayLen,
        W::LocalGet(ARGUMENTS),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::ArrayLen,
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(CLASSES),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    read_element(ARGUMENTS, INDEX, storage, code);
    code.push(W::LocalSet(ARGUMENT));
    read_element(CLASSES, INDEX, storage, code);
    code.extend([
        W::LocalTee(PARAMETER),
        W::Call(primitive),
        W::If(BlockType::Empty),
    ]);
    if let Some(call) = accessor {
        // Validate against the actual primitive mirror. The host reads the
        // original boxed values, so the caller's argument array stays intact.
        code.push(W::Block(BlockType::Empty));
        for target in Primitive::VALUES {
            let param = super::super::Type::Primitive(target);
            let helper = if call == Call::Construct {
                InvokeHelper::ConstructorArgument(param)
            } else {
                InvokeHelper::MethodArgument(param)
            };
            code.extend([
                W::LocalGet(PARAMETER),
                W::Call(linker.primitive_mirror(target).1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::LocalGet(ARGUMENT),
                W::Call(linker.reflect_helper(helper)),
                W::Drop,
                W::Br(1),
                W::End,
            ]);
        }
        code.push(W::End);
    }
    code.extend([
        W::Else,
        W::LocalGet(ARGUMENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PARAMETER),
        W::LocalGet(ARGUMENT),
        W::Call(instance),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if let Some(call) = accessor {
        if call == Call::Construct {
            exceptions::open_catch(code);
            code.extend([
                W::LocalGet(ARGUMENT),
                W::LocalGet(PARAMETER),
                W::Call(documents::virtual_call(
                    Builtin::Class,
                    "getName",
                    "()Ljava/lang/String;",
                    linker,
                )?),
                W::Call(linker.reflect_helper(InvokeHelper::CastCause { unboxing: false })),
            ]);
            exceptions::close_catch(code);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([
            W::Call(linker.reflect_helper(InvokeHelper::ConversionFailure(call, None))),
            W::Unreachable,
        ]);
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
    }
    code.extend([W::End, W::End, W::End]);
    advance(INDEX, code);
    code.extend([W::End, W::End]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn resolve<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(Builtin::Class);
    let loader = documents::virtual_call(Builtin::Class, "getClassLoader", GET_LOADER, linker)?;
    let for_name = static_call(class, Builtin::Class, "forName", FOR_NAME, linker)?;
    code.extend([
        W::I32Const(0),
        W::LocalGet(owner),
        W::Call(loader),
        W::Call(for_name),
    ]);
    Ok(())
}

pub(super) fn read_element(array: u32, index: u32, ty: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(ty)),
        W::LocalGet(index),
        W::ArrayGet(ty),
    ]);
}

pub(super) fn advance(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

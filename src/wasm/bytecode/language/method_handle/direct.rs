//! Constant-pool handles retain the symbolic owner's access rights and a
//! directly linked adapter. Each entry has stable identity across ldc uses.
use super::*;
use crate::wasm::bytecode::{
    classes::OBJECT,
    constant_dynamic,
    exceptions::{self, LinkageFailure},
};
use wasm_encoder::HeapType;

const SYNTHETIC: i32 = LAYOUT_BASE + 3;
pub(in crate::wasm::bytecode) const BASE: i32 = SYNTHETIC + 1;

// Share the adapter dispatch table without exposing a fictitious Java member
// through Lookup.revealDirect or MethodHandles.reflectAs.
pub(in crate::wasm::bytecode) fn synthetic<R: Read + Seek>(
    ty: u32,
    owner: u32,
    body: Body,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(HANDLE);
    let adapter = linker.synthetic_adapter(owner, body);
    code.extend([
        W::Call(ty),
        W::I32Const(BASE + adapter as i32),
        W::RefI31,
        W::I32Const(SYNTHETIC),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

pub(in crate::wasm::bytecode) fn literal<R: Read + Seek>(
    owner: u32,
    index: u16,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (handle, class_index) = linker
        .classes
        .file(owner)
        .context("missing method handle caller")?
        .method_handle_with_class(index)?;
    let class = linker.builtin_instance(HANDLE);
    let result = Value::Ref(class);
    let signature = Signature {
        params: vec![],
        result: Some(result),
    };
    // A CONSTANT_MethodHandle resolves its member's CONSTANT_Class. Direct
    // bytecode references to that same entry share the resolution result.
    linker.begin_module_reference(owner, class_index);
    let resolved = constant_dynamic::direct_handle(owner, &handle, linker);
    let check = linker.finish_module_operand();
    let (ty, adapter, varargs) = match resolved {
        Ok(target) => target,
        Err(error) => {
            let mut code = check.into_iter().map(W::Call).collect::<Vec<_>>();
            if handle.kind <= 4 && constant_dynamic::illegal_field_access(&error) {
                constant_dynamic::throw_field_access(linker, &mut code);
            } else {
                let failure = error.downcast::<LinkageFailure>()?;
                let class = linker.exception(failure.class);
                if let Some(message) = failure.message {
                    exceptions::throw_new_with_message(
                        class,
                        W::Call(concat::word(&message, linker)),
                        &mut code,
                    );
                } else {
                    code.extend(exceptions::throw_new(class));
                }
            }
            code.push(W::End);
            return Ok((signature, Body::new([], code)));
        }
    };
    let slot = linker.global(result);
    let mut code = vec![W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(check.into_iter().map(W::Call));
    new_handle(ty, adapter, varargs, 0, linker, &mut code);
    code.extend([W::GlobalSet(slot), W::End, W::GlobalGet(slot), W::End]);
    Ok((signature, Body::new(varargs.then_some(PAYLOAD), code)))
}

pub(super) fn new_handle<R: Read + Seek>(
    ty: u32,
    adapter: u32,
    varargs: bool,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Call(ty));
    new_typed_handle(adapter, varargs, temporary, linker, code);
}

pub(super) fn new_typed_handle<R: Read + Seek>(
    adapter: u32,
    varargs: bool,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(HANDLE);
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(BASE + adapter as i32),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    if varargs {
        code.push(W::LocalSet(temporary));
        varargs::wrap(class, temporary, code);
    }
}

pub(super) fn invoke<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, KIND, 0, code);
    code.extend([W::I32Const(SYNTHETIC), W::I32GeS, W::If(BlockType::Empty)]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(SYNTHETIC),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(class, TARGET, 0, code);
    code.extend([W::RefCastNonNull(HeapType::I31), W::I31GetU, W::Else]);
    field(class, KIND, 0, code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(linker.direct_handle_dispatch()),
        W::Return,
        W::End,
    ]);
}

// Dense adapter IDs let the final linker select a target without searching
// reflection metadata. A balanced tree bounds the Wasm nesting depth.
pub(in crate::wasm::bytecode) fn dispatch(
    adapters: &[u32],
    mut register: impl FnMut(usize, Signature, Body) -> u32,
) -> (Signature, Body) {
    fn emit(code: &mut Vec<W<'static>>, start: i32, adapters: &[u32]) {
        match adapters {
            [] => code.push(W::Unreachable),
            [adapter] => code.extend([W::LocalGet(1), W::Call(*adapter)]),
            _ => {
                let mid = adapters.len() / 2;
                let pivot = start + mid as i32;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(pivot),
                    W::I32LtS,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                emit(code, start, &adapters[..mid]);
                code.push(W::Else);
                emit(code, pivot, &adapters[mid..]);
                code.push(W::End);
            }
        }
    }
    let signature = Signature {
        params: vec![Value::Int, Value::Ref(OBJECT)],
        result: Some(Value::Ref(OBJECT)),
    };
    // Bound the size of the control-flow graph compiled by Wasmtime.
    const PAGE: usize = 512;
    let mut code = Vec::new();
    if adapters.len() <= PAGE {
        emit(&mut code, BASE, adapters);
    } else {
        for (index, entries) in adapters.chunks(PAGE).enumerate() {
            let start = BASE + (index * PAGE) as i32;
            let mut page = Vec::new();
            emit(&mut page, start, entries);
            page.push(W::End);
            let function = register(index, signature.clone(), Body::new([], page));
            code.extend([
                W::LocalGet(0),
                W::I32Const(start + entries.len() as i32),
                W::I32LtS,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(function),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::Unreachable);
    }
    code.push(W::End);
    (signature, Body::new([], code))
}

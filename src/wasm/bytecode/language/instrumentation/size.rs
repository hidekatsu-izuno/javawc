//! Shallow size in guest bytes, independent of the Wasmtime collector.
use crate::wasm::bytecode::{
    Body, Signature, Value,
    arrays::{ARRAY_HEAP, element_width},
    classes::{Classes, OBJECT},
    exceptions::Builtin,
};
use crate::wasm::object_layout::{ALIGN, ARRAY_HEADER, Layout};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

fn instance<R: Read + Seek>(classes: &Classes<R>, class: u32) -> i64 {
    let mut layout = Layout::new(classes.target_release());
    let chain: Vec<_> = classes.ancestors(class).collect();
    for owner in chain.into_iter().rev() {
        if owner == OBJECT {
            continue;
        }
        if let Some(file) = classes.file(owner) {
            layout.declared(&file);
            continue;
        }
        if let Some(base) = Layout::platform(classes.name(owner), classes.target_release()) {
            layout = base;
            continue;
        }
        match classes.builtin(owner) {
            Some(Builtin::Wrapper(p)) => {
                layout.add(i64::from(element_width(p.descriptor().as_bytes()[0])))
            }
            _ => {
                // Rust-backed classes can use a different set of fields from
                // OpenJDK. Estimate only their own guest storage at this level.
                let inherited = classes.field_index(owner, 0) as usize;
                layout.fields(classes.field_types(owner).skip(inherited).map(|t| match t {
                    ValType::I64 | ValType::F64 => b'J',
                    ValType::Ref(_) => b'L',
                    _ => b'I',
                }));
            }
        }
    }
    layout.size()
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    classes: &Classes<R>,
    receivers: impl Iterator<Item = u32>,
    defined_size: Option<u32>,
) -> (Signature, Body) {
    // The caller checks null before entering this helper. Use the GC heap
    // types directly so a measurement never initializes a class or creates a mirror.
    let mut code = vec![
        W::LocalGet(0),
        W::RefTestNonNull(ARRAY_HEAP),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I64ExtendI32U,
    ];
    // int, float, reference and multidimensional arrays have four-byte slots.
    code.push(W::I64Const(4));
    for name in ["[Z", "[B", "[S", "[C", "[J", "[D"] {
        if let Some(heap) = classes.loaded(name) {
            code.extend([
                W::I64Const(i64::from(element_width(name.as_bytes()[1]))),
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(heap)),
                W::I32Eqz,
                W::Select,
            ]);
        }
    }
    code.extend([
        W::I64Mul,
        W::I64Const(ARRAY_HEADER + ALIGN - 1),
        W::I64Add,
        W::I64Const(-ALIGN),
        W::I64And,
        W::Return,
        W::End,
    ]);
    // Classes published by another image need their defining loader's
    // metadata. Zero from the host means this is a local Wasm receiver.
    if let Some(query) = defined_size {
        let structure = HeapType::Abstract {
            shared: false,
            ty: wasm_encoder::AbstractHeapType::Struct,
        };
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(structure),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::RefCastNonNull(structure),
            W::Call(query),
            W::LocalTee(1),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    // As in Object.getClass, subtypes must be tested before their bases.
    for class in receivers {
        if class == OBJECT || classes.component(class).is_some() {
            continue;
        }
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
            W::I64Const(instance(classes, class)),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::I64Const(crate::wasm::object_layout::aligned_header_size()),
        W::End,
    ]);
    (
        Signature {
            params: vec![Value::Ref(OBJECT)],
            result: Some(Value::Long),
        },
        Body::new(defined_size.map(|_| ValType::I64), code),
    )
}

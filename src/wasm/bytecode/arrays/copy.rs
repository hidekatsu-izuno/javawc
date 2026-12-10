use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{ARRAY_HEAP, Component, RuntimeArrayTypes, TypeTests};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::{Classes, OBJECT},
    exceptions::{PAYLOAD, throw_new},
};

const SOURCE: u32 = 0;
const SOURCE_POSITION: u32 = 1;
const DESTINATION: u32 = 2;
const DESTINATION_POSITION: u32 = 3;
const COUNT: u32 = 4;
const CAPACITY: u32 = 5;
const CURSOR: u32 = 6;
const VALUE: u32 = 7;

pub(in crate::wasm::bytecode) struct ArrayCopy {
    pub null_pointer: u32,
    pub bounds: u32,
    pub incompatible: u32,
    pub store_check: u32,
}

impl ArrayCopy {
    pub fn signature() -> Signature {
        use Value::{Int, Ref};
        Signature {
            params: vec![Ref(OBJECT), Int, Ref(OBJECT), Int, Int],
            result: None,
        }
    }

    pub fn emit<R>(
        &self,
        classes: &Classes<R>,
        runtime: Option<RuntimeArrayTypes<'_>>,
        tests: &TypeTests,
    ) -> Body {
        let mut code = Vec::from([
            W::LocalGet(SOURCE),
            W::RefIsNull,
            W::LocalGet(DESTINATION),
            W::RefIsNull,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(throw_new(self.null_pointer));
        code.push(W::End);

        for class in classes
            .java_types()
            .filter(|&class| matches!(classes.component(class), Some(Component::Primitive(_))))
        {
            check_type(class, &mut code);
            check_bounds(self.bounds, &mut code);
            bulk_copy(class, &mut code);
            code.extend([W::Return, W::End]);
        }
        if let Some(storage) = classes.reference_array() {
            check_type(storage, &mut code);
            check_bounds(self.bounds, &mut code);
            if runtime.is_some() {
                code.extend([
                    W::LocalGet(SOURCE),
                    W::LocalGet(DESTINATION),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                bulk_copy(storage, &mut code);
                code.extend([W::Return, W::End]);
            }
            for target in classes
                .java_types()
                .filter(|&class| matches!(classes.component(class), Some(Component::Reference(_))))
            {
                code.extend([
                    W::LocalGet(DESTINATION),
                    W::RefTestNonNull(HeapType::Concrete(target)),
                    W::If(BlockType::Empty),
                ]);
                tests.call_or_emit(classes, SOURCE, target, runtime, &mut code);
                code.push(W::If(BlockType::Empty));
                bulk_copy(storage, &mut code);
                code.extend([W::Return, W::End, W::End]);
            }
            checked_copy(storage, self.store_check, &mut code);
            code.extend([W::Return, W::End]);
        }
        code.extend(throw_new(self.incompatible));
        code.push(W::End);

        Body::new([ValType::I32, ValType::I32, PAYLOAD], code)
    }
}

fn check_type(class: u32, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(class);
    code.extend([
        W::LocalGet(SOURCE),
        W::RefTestNonNull(heap),
        W::LocalGet(DESTINATION),
        W::RefTestNonNull(heap),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
}

fn check_bounds(exception: u32, code: &mut Vec<W<'static>>) {
    for (array, position) in [
        (SOURCE, SOURCE_POSITION),
        (DESTINATION, DESTINATION_POSITION),
    ] {
        // Unsigned comparisons reject negative inputs and keep the sum from overflowing.
        code.extend([
            W::LocalGet(array),
            W::RefCastNonNull(ARRAY_HEAP),
            W::ArrayLen,
            W::LocalTee(CAPACITY),
            W::LocalGet(position),
            W::I32LtU,
            W::LocalGet(COUNT),
            W::LocalGet(CAPACITY),
            W::LocalGet(position),
            W::I32Sub,
            W::I32GtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(throw_new(exception));
        code.push(W::End);
    }
}

fn bulk_copy(class: u32, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(class);
    code.extend([
        W::LocalGet(DESTINATION),
        W::RefCastNonNull(heap),
        W::LocalGet(DESTINATION_POSITION),
        W::LocalGet(SOURCE),
        W::RefCastNonNull(heap),
        W::LocalGet(SOURCE_POSITION),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: class,
            array_type_index_src: class,
        },
    ]);
}

fn checked_copy(storage: u32, store_check: u32, code: &mut Vec<W<'static>>) {
    // Only distinct arrays can reach this path. Preserve the successful prefix
    // if a later element cannot be stored in the destination.
    let heap = HeapType::Concrete(storage);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(DESTINATION),
        W::LocalGet(SOURCE),
        W::RefCastNonNull(heap),
        W::LocalGet(SOURCE_POSITION),
        W::LocalGet(CURSOR),
        W::I32Add,
        W::ArrayGet(storage),
        W::LocalTee(VALUE),
        W::Call(store_check),
        W::LocalGet(DESTINATION),
        W::RefCastNonNull(heap),
        W::LocalGet(DESTINATION_POSITION),
        W::LocalGet(CURSOR),
        W::I32Add,
        W::LocalGet(VALUE),
        W::ArraySet(storage),
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(CURSOR),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

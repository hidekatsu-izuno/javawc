//! Destruction records live in the deployment, with direct WasmGC references
//! to the owner and dependent. Only beans with callbacks need records.
use super::*;

pub(in crate::wasm::bytecode) struct Dependents {
    head: u32,
    array: u32,
    pub(in crate::wasm::bytecode) release: u32,
    callbacks: std::collections::BTreeMap<u32, Vec<u32>>,
}

impl Dependents {
    pub(in crate::wasm::bytecode) fn new(head: u32, array: u32, release: u32) -> Self {
        Self {
            head,
            array,
            release,
            callbacks: Default::default(),
        }
    }

    pub(super) fn attach(
        &mut self,
        class: u32,
        callbacks: Vec<u32>,
        owner: u32,
        instance: u32,
        code: &mut Vec<W<'static>>,
    ) {
        self.callbacks.entry(class).or_insert(callbacks);
        code.extend([
            W::LocalGet(owner),
            W::LocalGet(instance),
            W::I32Const(class as i32),
            W::RefI31,
            W::GlobalGet(self.head),
            W::ArrayNewFixed {
                array_type_index: self.array,
                array_size: 4,
            },
            W::GlobalSet(self.head),
        ]);
    }

    pub(super) fn register(
        &mut self,
        class: u32,
        callbacks: Vec<u32>,
        product: u32,
        code: &mut Vec<W<'static>>,
    ) {
        // Factory locals are owner, optional provider queue, instance, record.
        // The deployment list owns one record per direct injection or active
        // provider. Provider results are appended to its private FIFO.
        let array = self.array;
        let cast = || W::RefCastNonNull(HeapType::Concrete(array));
        let record = || W::ArrayNewFixed {
            array_type_index: array,
            array_size: 4,
        };
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        self.attach(class, callbacks, 0, 2, code);
        code.extend([
            W::Else,
            // Queue entries use slot zero for the reference exposed to Java.
            // A producer keeps a separate holder in slot one for disposal.
            W::LocalGet(product),
            W::LocalGet(2),
            W::I32Const(class as i32),
            W::RefI31,
            W::RefNull(NULL_REF),
            record(),
            W::LocalSet(3),
            W::LocalGet(1),
            cast(),
            W::I32Const(0),
            W::ArrayGet(array),
            W::RefIsNull,
            W::If(BlockType::Empty),
            // When Instance.destroy removed the final dependent the queue
            // remains registered with its owner and has a non-null marker.
            W::LocalGet(1),
            cast(),
            W::I32Const(1),
            W::ArrayGet(array),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::I32Const(0),
            W::RefI31,
            W::GlobalGet(self.head),
            record(),
            W::GlobalSet(self.head),
            W::End,
            W::LocalGet(1),
            cast(),
            W::I32Const(0),
            W::LocalGet(3),
            W::ArraySet(array),
            W::Else,
            W::LocalGet(1),
            cast(),
            W::I32Const(1),
            W::ArrayGet(array),
            cast(),
            W::I32Const(3),
            W::LocalGet(3),
            W::ArraySet(array),
            W::End,
            W::LocalGet(1),
            cast(),
            W::I32Const(1),
            W::LocalGet(3),
            W::ArraySet(array),
            W::End,
        ]);
    }

    pub(in crate::wasm::bytecode) fn body(&self) -> (Signature, Body) {
        // Locals 1 and 2 are reserved by remember_failure.
        const CURRENT: u32 = 3;
        const PREVIOUS: u32 = 4;
        const INSTANCE: u32 = 5;
        const CLASS: u32 = 6;
        let array = self.array;
        let cast = || W::RefCastNonNull(HeapType::Concrete(array));
        let get = |index| {
            [
                W::LocalGet(CURRENT),
                cast(),
                W::I32Const(index),
                W::ArrayGet(array),
            ]
        };
        let mut code = Vec::new();
        if !self.callbacks.is_empty() {
            // Unlink each record before invoking application code. A callback
            // may itself acquire a provider or release another component.
            code.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                // A queue is an internal owner. Pop its head without a global scan.
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(array)),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(),
                W::I32Const(0),
                W::ArrayGet(array),
                W::LocalTee(CURRENT),
                W::RefIsNull,
                W::BrIf(2),
                W::LocalGet(0),
                cast(),
                W::I32Const(0),
            ]);
            code.extend(get(3));
            code.push(W::ArraySet(array));
            code.extend(get(3));
            code.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(),
                W::I32Const(1),
                W::RefNull(NULL_REF),
                W::ArraySet(array),
                W::End,
                W::Else,
                W::RefNull(NULL_REF),
                W::LocalSet(PREVIOUS),
                W::GlobalGet(self.head),
                W::LocalSet(CURRENT),
                W::Loop(BlockType::Empty),
                W::LocalGet(CURRENT),
                W::RefIsNull,
                // Leave the search loop, queue branch and outer release loop.
                W::BrIf(3),
            ]);
            code.extend(get(0));
            code.extend([
                W::LocalGet(0),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(CURRENT),
                W::LocalSet(PREVIOUS),
            ]);
            code.extend(get(3));
            code.extend([W::LocalSet(CURRENT), W::Br(1), W::End, W::End]);
            code.extend([W::LocalGet(PREVIOUS), W::RefIsNull, W::If(BlockType::Empty)]);
            code.extend(get(3));
            code.extend([
                W::GlobalSet(self.head),
                W::Else,
                W::LocalGet(PREVIOUS),
                cast(),
                W::I32Const(3),
            ]);
            code.extend(get(3));
            code.extend([W::ArraySet(array), W::End, W::End]);
            code.extend(get(1));
            code.push(W::LocalSet(INSTANCE));
            code.extend(get(2));
            code.extend([
                W::RefCastNonNull(HeapType::I31),
                W::I31GetU,
                W::LocalSet(CLASS),
            ]);
            for (&class, methods) in &self.callbacks {
                code.extend([
                    W::LocalGet(CLASS),
                    W::I32Const(class as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                for &method in methods {
                    remember_failure([W::LocalGet(INSTANCE), W::Call(method)], &mut code);
                }
                code.push(W::End);
            }
            remember_failure([W::LocalGet(INSTANCE), W::Call(self.release)], &mut code);
            code.extend([W::Br(0), W::End, W::End]);
            throw_failure(&mut code);
        }
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT)],
                result: None,
            },
            Body::new(
                [PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
                code,
            ),
        )
    }
}

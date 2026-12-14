use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{ARRAY_HEAP, Component, RuntimeArrayTypes, TypeTests};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::{Classes, OBJECT},
    concat::word,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD, throw_new, throw_new_with_message},
    link::Linker,
};

const SOURCE: u32 = 0;
const SOURCE_POSITION: u32 = 1;
const DESTINATION: u32 = 2;
const DESTINATION_POSITION: u32 = 3;
const COUNT: u32 = 4;
const CAPACITY: u32 = 5;
const CURSOR: u32 = 6;
const VALUE: u32 = 7;

const BOUNDS: i32 = 0;
const TYPE: i32 = 1;
const ELEMENT: i32 = 2;

pub(in crate::wasm::bytecode) struct ArrayCopy {
    pub message: Option<u32>,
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
            check_bounds(self, &mut code);
            bulk_copy(class, &mut code);
            code.extend([W::Return, W::End]);
        }
        if let Some(storage) = classes.reference_array() {
            check_type(storage, &mut code);
            check_bounds(self, &mut code);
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
            checked_copy(storage, self, &mut code);
            code.extend([W::Return, W::End]);
        }
        self.fail(TYPE, &mut code);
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

fn check_bounds(copy: &ArrayCopy, code: &mut Vec<W<'static>>) {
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
        copy.fail(BOUNDS, code);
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

fn checked_copy(storage: u32, copy: &ArrayCopy, code: &mut Vec<W<'static>>) {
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
        W::Call(copy.store_check),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    copy.fail(ELEMENT, code);
    code.extend([
        W::End,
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

impl ArrayCopy {
    fn fail(&self, reason: i32, code: &mut Vec<W<'static>>) {
        let exception = if reason == BOUNDS {
            self.bounds
        } else {
            self.incompatible
        };
        if let Some(message) = self.message {
            code.extend((SOURCE..=COUNT).map(W::LocalGet));
            code.extend([W::I32Const(reason), W::Call(message), W::LocalSet(VALUE)]);
            throw_new_with_message(exception, W::LocalGet(VALUE), code);
        } else {
            code.extend(throw_new(exception));
        }
    }

    // Keep reflection and formatting off the success path. Only this helper
    // inspects the actual component classes of the source and destination.
    pub fn message_body<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Body> {
        const REASON: u32 = 5;
        const FROM: u32 = 6;
        const TO: u32 = 7;
        let class_of = linker.object_class_function();
        let component = virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            linker,
        )?;
        let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
        let primitive = virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
        let assignable = virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?;
        let chars = linker.classes.load("[C")?;
        let decimal = [
            W::Call(linker.integral_chars()),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(linker.runtime_string()),
        ];
        let mut code = Vec::new();
        for (array, local, prefix) in [
            (SOURCE, FROM, "arraycopy: source type "),
            (DESTINATION, TO, "arraycopy: destination type "),
        ] {
            code.extend([
                W::LocalGet(array),
                W::Call(class_of),
                W::Call(component),
                W::LocalTee(local),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word(prefix, linker)),
                W::LocalGet(array),
                W::Call(class_of),
                W::Call(name),
                W::Call(word(" is not an array", linker)),
                W::Call(linker.concatenate_strings(3)),
                W::Return,
                W::End,
            ]);
        }
        let object_array = word("object array", linker);
        let type_name = |local| {
            [
                W::LocalGet(local),
                W::Call(primitive),
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(local),
                W::Call(name),
                W::Else,
                W::Call(object_array),
                W::End,
            ]
        };
        code.extend([W::LocalGet(REASON), W::I32Eqz, W::If(BlockType::Empty)]);
        // The VM tests both signs before checking the length and then the two
        // exclusive ends. An exclusive end can exceed Integer.MAX_VALUE.
        for (array, position, local, prefix, last) in [
            (
                SOURCE,
                SOURCE_POSITION,
                FROM,
                "arraycopy: source index ",
                false,
            ),
            (
                DESTINATION,
                DESTINATION_POSITION,
                TO,
                "arraycopy: destination index ",
                false,
            ),
            (
                SOURCE,
                SOURCE_POSITION,
                FROM,
                "arraycopy: last source index ",
                true,
            ),
            (
                DESTINATION,
                DESTINATION_POSITION,
                TO,
                "arraycopy: last destination index ",
                true,
            ),
        ] {
            if last && array == SOURCE {
                code.extend([
                    W::LocalGet(COUNT),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::Call(word("arraycopy: length ", linker)),
                    W::LocalGet(COUNT),
                    W::I64ExtendI32S,
                ]);
                code.extend(decimal.clone());
                code.extend([
                    W::Call(word(" is negative", linker)),
                    W::Call(linker.concatenate_strings(3)),
                    W::Return,
                    W::End,
                ]);
            }
            let length = [
                W::LocalGet(array),
                W::RefCastNonNull(ARRAY_HEAP),
                W::ArrayLen,
            ];
            code.push(W::LocalGet(position));
            if last {
                code.extend([W::LocalGet(COUNT), W::I32Add]);
                code.extend(length.clone());
                code.push(W::I32GtU);
            } else {
                code.extend([W::I32Const(0), W::I32LtS]);
            }
            code.extend([
                W::If(BlockType::Empty),
                W::Call(word(prefix, linker)),
                W::LocalGet(position),
                W::I64ExtendI32S,
            ]);
            if last {
                code.extend([W::LocalGet(COUNT), W::I64ExtendI32S, W::I64Add]);
            }
            code.extend(decimal.clone());
            code.push(W::Call(word(" out of bounds for ", linker)));
            code.extend(type_name(local));
            code.push(W::Call(word("[", linker)));
            code.extend(length);
            code.push(W::I64ExtendI32U);
            code.extend(decimal.clone());
            code.extend([
                W::Call(word("]", linker)),
                W::Call(linker.concatenate_strings(7)),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::Unreachable, W::End]);
        let mismatch = word("arraycopy: type mismatch: can not copy ", linker);
        let into = word("[] into ", linker);
        let brackets = word("[]", linker);
        code.extend([
            W::LocalGet(REASON),
            W::I32Const(ELEMENT),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(FROM),
            W::LocalGet(TO),
            W::Call(assignable),
            W::If(BlockType::Empty),
            W::Call(word(
                "arraycopy: element type mismatch: can not cast one of the elements of ",
                linker,
            )),
            W::LocalGet(FROM),
            W::Call(name),
            W::Call(word("[] to the type of the destination array, ", linker)),
            W::LocalGet(TO),
            W::Call(name),
            W::Call(linker.concatenate_strings(4)),
            W::Return,
            W::End,
            W::Call(mismatch),
            W::LocalGet(FROM),
            W::Call(name),
            W::Call(into),
            W::LocalGet(TO),
            W::Call(name),
            W::Call(brackets),
            W::Call(linker.concatenate_strings(5)),
            W::Return,
            W::End,
            W::Call(mismatch),
        ]);
        code.extend(type_name(FROM));
        code.push(W::Call(into));
        code.extend(type_name(TO));
        code.extend([
            W::Call(brackets),
            W::Call(linker.concatenate_strings(5)),
            W::End,
        ]);
        Ok(Body::new([PAYLOAD, PAYLOAD], code))
    }
}

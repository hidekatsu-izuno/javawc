//! Shared annotation searches for parameters and declaration metadata.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::OBJECT,
    collections,
    documents::virtual_call,
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    streams,
};

use super::Class;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Query {
    Find,
    ByType,
}

impl Query {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let row = linker.classes.load("[Ljava/lang/annotation/Annotation;")?;
        let mirror = linker.classes.load_builtin(Builtin::Class);
        let annotation_type = virtual_call(
            Builtin::Annotation(Class::Annotation),
            "annotationType",
            "()Ljava/lang/Class;",
            linker,
        )?;
        let mut code = Vec::new();
        let (result, locals) = match self {
            Self::Find => {
                find(row, annotation_type, &mut code);
                (
                    linker
                        .classes
                        .load_builtin(Builtin::Annotation(Class::Annotation)),
                    &[ValType::I32, PAYLOAD][..],
                )
            }
            Self::ByType => {
                collect_by_type(row, annotation_type, linker, &mut code)?;
                (row, &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD][..])
            }
        };
        code.push(W::End);
        Ok((
            Signature {
                params: vec![Value::Ref(row), Value::Ref(mirror)],
                result: Some(Value::Ref(result)),
            },
            Body::new(locals.iter().copied(), code),
        ))
    }
}

fn find(row_array: u32, annotation_type: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(row_array)),
        W::ArrayLen,
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(row_array)),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(2),
        W::ArrayGet(row_array),
        W::LocalTee(3),
        W::Call(annotation_type),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
}

fn collect_by_type<R: Read + Seek>(
    row_array: u32,
    annotation_type: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ROW: u32 = 0;
    const INDEX: u32 = 2;
    const ENTRY: u32 = 3;
    const LIST: u32 = 4;
    const INDIRECT: u32 = 5;
    let array_list = Builtin::Collections(collections::Class::ArrayList);
    let list = linker.builtin_instance(array_list);
    let init = linker
        .construct(
            OBJECT,
            &MethodRef {
                class: array_list.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            list,
            list,
        )?
        .expect("ArrayList constructor");
    let size = virtual_call(array_list, "size", "()I", linker)?;
    let add = virtual_call(array_list, "add", "(Ljava/lang/Object;)Z", linker)?;
    let add_all = virtual_call(array_list, "addAll", "(Ljava/util/Collection;)Z", linker)?;
    let to_array = virtual_call(
        array_list,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    let as_list = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::Streams(streams::Class::Arrays).name().into(),
            name: "asList".into(),
            descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
        },
        false,
    )?;
    let new_array = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::ReflectArray.name().into(),
            name: "newInstance".into(),
            descriptor: "(Ljava/lang/Class;I)Ljava/lang/Object;".into(),
        },
        false,
    )?;
    let repeatable = linker.repeatable_annotations();
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(LIST),
        W::Call(init),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ROW),
        W::RefCastNonNull(HeapType::Concrete(row_array)),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ROW),
        W::RefCastNonNull(HeapType::Concrete(row_array)),
        W::LocalGet(INDEX),
        W::ArrayGet(row_array),
        W::LocalTee(ENTRY),
        W::Call(annotation_type),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::LocalGet(ENTRY),
        W::Call(add),
        W::Drop,
        W::Else,
        W::LocalGet(1),
        W::LocalGet(ENTRY),
        W::Call(repeatable),
        W::LocalTee(INDIRECT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::LocalGet(INDIRECT),
        W::Call(as_list),
        W::Call(add_all),
        W::Drop,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LIST),
        W::LocalGet(1),
        W::LocalGet(LIST),
        W::Call(size),
        W::Call(new_array),
        W::Call(to_array),
    ]);
    Ok(())
}

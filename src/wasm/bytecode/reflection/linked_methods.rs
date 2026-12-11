//! Origin information for Method objects backed by an image's reflection table.

use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::{
    Import,
    method_metadata::{INVOCATION_DETAILS, Query},
};

use super::super::{
    Body, Signature, Value,
    classes::OBJECT,
    exceptions::{self, Builtin},
    link::{Linker, NULL_REF},
    resource,
};
use super::{Kind, PAYLOAD, Read, Result, Seek, method_object_with_id};

pub(in crate::wasm::bytecode) fn origin<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let value = Value::Ref(OBJECT);
    let global = linker.global(value);
    (
        Signature {
            params: Vec::new(),
            result: Some(value),
        },
        resource::singleton(OBJECT, global, []),
    )
}

pub(in crate::wasm::bytecode) fn factory<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let method = linker.builtin_instance(Builtin::Method);
    let mut code = Vec::new();
    method_object_with_id(Kind::Method, method, W::LocalGet(0), None, &mut code);
    code.extend([
        W::LocalTee(1),
        W::RefCastNonNull(HeapType::Concrete(method)),
        W::Call(linker.linked_method_origin()),
        W::RefCastNonNull(HeapType::Concrete(OBJECT)),
        W::RefFunc(linker.linked_method_metadata()),
        W::Call(linker.import(Import::RegisterLinkedMethodMetadata)),
        W::LocalGet(1),
        W::End,
    ]);
    (
        Signature {
            params: vec![Value::Int],
            result: Some(Value::Ref(method)),
        },
        Body::new([PAYLOAD], code),
    )
}

pub(in crate::wasm::bytecode) fn read<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let integers = linker.classes.load("[I")?;
    let mut code = vec![
        W::LocalGet(1),
        W::I32Const(INVOCATION_DETAILS),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.linked_method_details()),
        W::Return,
        W::End,
    ];
    let release = linker.classes.target_release();
    for query in Query::ALL
        .into_iter()
        .filter(|query| query.available(release))
    {
        code.extend([
            W::LocalGet(1),
            W::I32Const(query as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
        ]);
        if query == Query::Equals {
            code.push(W::LocalGet(2));
        }
        code.push(W::Call(linker.local_method_metadata(query)));
        if query.scalar() {
            code.push(W::ArrayNewFixed {
                array_type_index: integers,
                array_size: 1,
            });
        }
        code.extend([W::Return, W::End]);
    }
    code.extend([W::Unreachable, W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(method), Value::Int, Value::Ref(OBJECT)],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([], code),
    ))
}

pub(in crate::wasm::bytecode) fn forward<R: Read + Seek>(
    query: Query,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let (_, descriptor) = query.signature();
    let mut signature = Signature::parse(descriptor, |class| linker.classes.load(class))?;
    signature.params.insert(0, Value::Ref(method));
    let argument = if query == Query::Equals {
        W::LocalGet(1)
    } else {
        W::RefNull(NULL_REF)
    };
    let first = signature.params.len() as u32;
    let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(method)),
        W::Call(linker.linked_method_origin()),
        W::RefCastNonNull(HeapType::Concrete(OBJECT)),
        W::I32Const(query as i32),
        argument,
        W::Call(linker.import(Import::ReadLinkedMethodMetadata)),
        W::LocalSet(first + 1),
        W::LocalSet(first),
        W::If(BlockType::Empty),
        W::LocalGet(first + u32::from(!query.scalar())),
        W::Return,
        W::End,
    ]);
    code.extend((0..first).map(W::LocalGet));
    code.extend([W::Call(linker.local_method_metadata(query)), W::End]);
    Ok((signature, Body::new([ValType::I32, PAYLOAD], code)))
}

pub(in crate::wasm::bytecode) fn equals<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let mut code = vec![
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(method)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ];
    for query in [Query::Owner, Query::ReturnType, Query::Name] {
        let (name, descriptor) = query.signature();
        let get = linker.linked_method_accessor(name, descriptor);
        code.extend([W::LocalGet(0), W::Call(get), W::LocalGet(1), W::Call(get)]);
        code.push(if query == Query::Name {
            W::Call(linker.string_equals())
        } else {
            W::RefEq
        });
        return_false_if_different(&mut code);
    }
    let (name, descriptor) = Query::ParameterTypes.signature();
    let params = linker.linked_method_accessor(name, descriptor);
    let (left, right, count, index) = (2, 3, 4, 5);
    let heap = HeapType::Concrete(classes);
    code.extend([
        W::LocalGet(0),
        W::Call(params),
        W::LocalTee(left),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::LocalTee(count),
        W::LocalGet(1),
        W::Call(params),
        W::LocalTee(right),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I32Eq,
    ]);
    return_false_if_different(&mut code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(left),
        W::RefCastNonNull(heap),
        W::LocalGet(index),
        W::ArrayGet(classes),
        W::LocalGet(right),
        W::RefCastNonNull(heap),
        W::LocalGet(index),
        W::ArrayGet(classes),
        W::RefEq,
    ]);
    return_false_if_different(&mut code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(method), Value::Ref(OBJECT)],
            result: Some(Value::Int),
        },
        Body::new([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32], code),
    ))
}

fn return_false_if_different(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

//! Origin information for objects backed by a Wasm image's reflection table.

use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::{
    Import,
    method_metadata::{FieldAccess, INVOCATION_DETAILS, Owner, Query},
};

use super::super::{
    Body, Signature, Value,
    classes::OBJECT,
    exceptions::{self, Builtin},
    link::{Linker, NULL_REF},
    resource,
};
use super::generic::types::Class as Generic;
use super::{Kind, PAYLOAD, Read, Result, Seek, method_object_with_id};

pub(in crate::wasm::bytecode) fn builtin(owner: Owner) -> Builtin {
    match owner {
        Owner::Method => Builtin::Method,
        Owner::Constructor => Builtin::ReflectConstructor,
        Owner::Field => Builtin::Field,
        Owner::Parameter => Builtin::ReflectParameter,
        Owner::TypeVariable => Builtin::Generic(Generic::VariableImpl),
        Owner::AnnotatedType => Builtin::Generic(Generic::AnnotatedImpl),
    }
}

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
    owner: Owner,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let kind = match owner {
        Owner::Method => Kind::Method,
        Owner::Constructor => Kind::Constructor,
        Owner::Field => Kind::Field,
        _ => unreachable!("reflection table member"),
    };
    let method = linker.builtin_instance(builtin(owner));
    let mut code = Vec::new();
    method_object_with_id(kind, method, W::LocalGet(0), None, &mut code);
    register(owner, linker, &mut code);
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Int],
            result: Some(Value::Ref(method)),
        },
        Body::new([], code),
    )
}

pub(in crate::wasm::bytecode) fn parameter_registration<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let class = linker.builtin_instance(Builtin::ReflectParameter);
    let mut code = vec![W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))];
    linker.register_reflection_object(class, &mut code);
    register(Owner::Parameter, linker, &mut code);
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(class)),
        },
        Body::new([], code),
    )
}

pub(in crate::wasm::bytecode) fn register<R: Read + Seek>(
    owner: Owner,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    register_executable(owner, None, linker, code);
}

pub(super) fn register_executable<R: Read + Seek>(
    owner: Owner,
    adapter: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let mask = owner.queries(linker.classes.target_release()).fold(
        u64::from(matches!(owner, Owner::Method | Owner::Field)),
        |mask, query| mask | query.bit(),
    );
    code.extend([
        W::Call(linker.linked_method_origin()),
        W::RefCastNonNull(HeapType::Concrete(OBJECT)),
        W::I64Const(mask as i64),
        W::RefFunc(linker.linked_reflection_metadata(owner)),
    ]);
    if let Some(adapter) = adapter {
        code.push(W::RefFunc(adapter));
    } else if owner == Owner::Field {
        code.push(W::RefFunc(linker.linked_field_storage()));
    }
    code.push(W::Call(linker.import(if adapter.is_some() {
        Import::RegisterProxyExecutable
    } else if owner == Owner::Field {
        Import::RegisterLinkedField
    } else {
        Import::RegisterReflectionMetadata
    })));
}

pub(in crate::wasm::bytecode) fn read<R: Read + Seek>(
    owner: Owner,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let receiver = linker.builtin_instance(builtin(owner));
    let integers = linker.classes.load("[I")?;
    let mut code = Vec::new();
    if matches!(owner, Owner::Method | Owner::Field) {
        code.extend([
            W::LocalGet(1),
            W::I32Const(INVOCATION_DETAILS),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        if owner == Owner::Method {
            code.extend([W::LocalGet(0), W::Call(linker.linked_method_details())]);
        } else {
            linker.classes.load("[Ljava/lang/Object;")?;
            for query in [
                Query::Owner,
                Query::Name,
                Query::FieldType,
                Query::Modifiers,
            ] {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.local_reflection_metadata(owner, query)),
                ]);
            }
            code.push(W::RefI31);
            code.push(W::ArrayNewFixed {
                array_type_index: linker
                    .classes
                    .reference_array()
                    .expect("reference array storage"),
                array_size: 4,
            });
        }
        code.extend([W::Return, W::End]);
    }
    for query in owner.queries(linker.classes.target_release()) {
        code.extend([
            W::LocalGet(1),
            W::I32Const(query as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
        ]);
        if query.has_operand() {
            code.push(W::LocalGet(2));
        }
        code.push(W::Call(linker.local_reflection_metadata(owner, query)));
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
            params: vec![Value::Ref(receiver), Value::Int, Value::Ref(OBJECT)],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([], code),
    ))
}

pub(in crate::wasm::bytecode) fn field_storage<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let field = linker.builtin_instance(Builtin::Field);
    let initialize = linker.initialize_mirror();
    let owner = linker.local_reflection_metadata(Owner::Field, Query::Owner);
    let get = linker.reflected_field_route(super::Call::Get(None));
    let set = linker.reflected_field_route(super::Call::Set(None));
    let mut code = vec![
        W::LocalGet(2),
        W::I32Const(FieldAccess::Initialize as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(owner),
        W::Call(initialize),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ];
    super::super::documents::field(field, super::MEMBER_ID, 0, &mut code);
    code.extend([
        W::LocalSet(4),
        W::LocalGet(2),
        W::I32Const(FieldAccess::Read as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(1),
        W::Call(get),
        W::Return,
        W::End,
        W::LocalGet(4),
        W::LocalGet(1),
        W::LocalGet(3),
        W::Call(set),
        W::RefNull(NULL_REF),
        W::End,
    ]);
    (
        Signature {
            params: vec![
                Value::Ref(field),
                Value::Ref(OBJECT),
                Value::Int,
                Value::Ref(OBJECT),
            ],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([ValType::I32], code),
    )
}

pub(in crate::wasm::bytecode) fn forward<R: Read + Seek>(
    owner: Owner,
    query: Query,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let receiver = linker.builtin_instance(builtin(owner));
    let (_, descriptor) = query.signature();
    let mut signature = Signature::parse(descriptor, |class| linker.classes.load(class))?;
    signature.params.insert(0, Value::Ref(receiver));
    let argument = if query.has_operand() {
        W::LocalGet(1)
    } else {
        W::RefNull(NULL_REF)
    };
    let first = signature.params.len() as u32;
    let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
    // A native application has no foreign members or run-time class IDs.
    if linker.classes.native_classes().is_none() {
        if owner != Owner::Field || linker.classes.shared_builtin_state() {
            code.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(receiver)),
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
        }
        if owner == Owner::Field && query.field_metadata().is_some() {
            super::defined::fields::forward_metadata(query, first, linker, &mut code);
        }
        if query.executable_metadata(owner).is_some() {
            super::defined::metadata::forward_executable(
                owner,
                query,
                first,
                first + 1,
                linker,
                &mut code,
            );
        }
    }
    code.extend((0..first).map(W::LocalGet));
    code.extend([
        W::Call(linker.local_reflection_metadata(owner, query)),
        W::End,
    ]);
    Ok((signature, Body::new([ValType::I32, PAYLOAD], code)))
}

pub(in crate::wasm::bytecode) fn equals<R: Read + Seek>(
    owner: Owner,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(builtin(owner));
    linker.classes.load("[Ljava/lang/Class;")?;
    let classes = linker
        .classes
        .reference_array()
        .expect("reference array storage");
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
    let keys: &[_] = match owner {
        Owner::Method => &[Query::Owner, Query::ReturnType, Query::Name],
        Owner::Field => &[Query::Owner, Query::FieldType, Query::Name],
        _ => &[Query::Owner],
    };
    for &query in keys {
        let (name, descriptor) = query.signature();
        let get = linker.linked_reflection_accessor(owner, name, descriptor);
        code.extend([W::LocalGet(0), W::Call(get), W::LocalGet(1), W::Call(get)]);
        code.push(if query == Query::Name {
            W::Call(linker.string_equals())
        } else {
            W::RefEq
        });
        return_false_if_different(&mut code);
    }
    let signature = Signature {
        params: vec![Value::Ref(method), Value::Ref(OBJECT)],
        result: Some(Value::Int),
    };
    if owner == Owner::Field {
        code.extend([W::I32Const(1), W::End]);
        return Ok((signature, Body::new([], code)));
    }
    let (name, descriptor) = Query::ParameterTypes.signature();
    let params = linker.linked_reflection_accessor(owner, name, descriptor);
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
        signature,
        Body::new([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32], code),
    ))
}

pub(in crate::wasm::bytecode) fn constructor_name<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let constructor = linker.builtin_instance(Builtin::ReflectConstructor);
    let string = linker.runtime_string();
    let name = super::super::documents::virtual_call(
        Builtin::Class,
        "getName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let owner = linker.local_reflection_metadata(Owner::Constructor, Query::Owner);
    Ok((
        Signature {
            params: vec![Value::Ref(constructor)],
            result: Some(Value::Ref(string)),
        },
        Body::new(
            [],
            vec![W::LocalGet(0), W::Call(owner), W::Call(name), W::End],
        ),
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

//! Read metadata for an executable whose class was defined after archive linkage.

use super::super::{MEMBER_ID, generic, linked_methods, method_object, parameters};
use super::*;
use crate::wasm::{
    archive_runtime::method_metadata::{Owner, Query},
    dynamic_class::ClassMetadata,
};

pub(in crate::wasm::bytecode) fn class_entry<R: Read + Seek>(
    class: u32,
    metadata: ClassMetadata,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    if metadata == ClassMetadata::RecordComponents {
        return super::super::Records::defined_entry(class, linker);
    }
    let mut code = vec![W::I32Const(class as i32)];
    if metadata.indexed() {
        code.push(W::LocalGet(0));
    }
    let query = linker.generic_query(generic::Query::defined_class(metadata));
    code.extend([W::Call(query), W::End]);
    Ok((
        Signature {
            params: metadata
                .indexed()
                .then_some(Value::Int)
                .into_iter()
                .collect(),
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([], code),
    ))
}

pub(in crate::wasm::bytecode) fn executable_entry<R: Read + Seek>(
    kind: Kind,
    member: u32,
    declaration: u32,
    owner: Owner,
    query: Query,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let executable = linker.builtin_instance(kind.builtin());
    let mut code = vec![W::LocalGet(0), W::GlobalSet(declaration)];
    // The metadata tables use the positive member ID in this image. Type variables
    // retain the original declaring executable supplied by the caller.
    method_object(kind, executable, member, None, &mut code);
    if owner == Owner::Parameter {
        let parameter = linker.builtin_instance(Builtin::ReflectParameter);
        parameters::metadata_receiver(parameter, 1, &mut code);
    }
    if query.has_operand() {
        code.push(W::LocalGet(2));
    }
    code.push(W::Call(linker.local_reflection_metadata(owner, query)));
    if query.scalar() {
        code.push(W::RefI31);
    }
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(OBJECT), Value::Int, Value::Ref(OBJECT)],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([], code),
    )
}

pub(in crate::wasm::bytecode) fn forward_executable<R: Read + Seek>(
    owner: Owner,
    query: Query,
    id: u32,
    declaration: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let position = if owner == Owner::Parameter {
        let parameter = linker.classes.load_builtin(linked_methods::builtin(owner));
        documents::field(parameter, parameters::EXECUTABLE, 0, code);
        let mut position = Vec::new();
        documents::field(parameter, parameters::INDEX, 0, &mut position);
        position
    } else {
        code.push(W::LocalGet(0));
        vec![W::I32Const(-1)]
    };
    let executable = linker.classes.load_builtin(Builtin::Executable);
    code.extend([
        W::LocalTee(declaration),
        W::RefCastNonNull(HeapType::Concrete(executable)),
        W::StructGet {
            struct_type_index: executable,
            field_index: MEMBER_ID,
        },
        W::LocalTee(id),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(id),
    ]);
    code.extend(position);
    code.extend([
        W::I32Const(query as i32),
        W::LocalGet(declaration),
        if query.has_operand() {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Call(linker.import(Import::ReadDefinedExecutableMetadata)),
    ]);
    if query.scalar() {
        code.extend([W::RefCastNonNull(HeapType::I31), W::I31GetU]);
    }
    code.extend([W::Return, W::End]);
}

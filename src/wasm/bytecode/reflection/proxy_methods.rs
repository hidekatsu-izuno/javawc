//! Creates the Method object cached by a generated proxy class.

use wasm_encoder::HeapType;

use crate::wasm::{
    archive_runtime::Import,
    dynamic_class::{DECLARING_CLASS_MAJOR_SHIFT, PUBLIC_DECLARING_CLASS},
};

use super::super::{link::NULL_REF, resource};
use super::{Body, Builtin, Linker, Member, Read, Result, Seek, Signature, Value, W};

pub(in crate::wasm::bytecode) fn cached<R: Read + Seek>(
    id: u32,
    member: &Member,
    adapter: Option<u32>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let global = linker.global(Value::Ref(method));
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let flags = i32::from(member.access)
        | (i32::from(member.owner_major) << DECLARING_CLASS_MAJOR_SHIFT)
        | (i32::from(linker.classes.access(member.owner) & crate::java::classfile::PUBLIC != 0)
            * PUBLIC_DECLARING_CLASS);
    // The member ID is local to the image that created the cached Method.
    let fields = [
        W::I32Const(0),
        W::I32Const(id as i32),
        W::RefNull(NULL_REF),
        W::Call(member.owner_mirror),
        W::Call(member.name),
    ]
    .into_iter()
    .chain(member.param_mirrors.iter().copied().map(W::Call))
    .chain([
        W::ArrayNewFixed {
            array_type_index: parameters,
            array_size: member.param_mirrors.len() as u32,
        },
        W::Call(member.result_mirror),
        W::I32Const(flags),
        W::I32Const(member.hash_code()),
    ]);
    let mut registration = Vec::new();
    if let Some(adapter) = adapter {
        registration.extend([
            W::GlobalGet(global),
            W::RefCastNonNull(HeapType::Concrete(method)),
            W::RefFunc(adapter),
            W::Call(linker.import(Import::RegisterProxyMethod)),
        ]);
    }
    Ok((
        Signature {
            params: Vec::new(),
            result: Some(Value::Ref(method)),
        },
        resource::registered_singleton(method, global, fields, registration),
    ))
}

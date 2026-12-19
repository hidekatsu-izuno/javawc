//! Creates the Method object cached by a generated proxy class.

use wasm_encoder::HeapType;

use crate::wasm::{
    archive_runtime::Import,
    dynamic_class::{DECLARING_CLASS_MAJOR_SHIFT, PUBLIC_DECLARING_CLASS},
};

use super::super::{documents, link::NULL_REF, resource};
use super::{Body, Builtin, Kind, Linker, Member, Read, Result, Seek, Signature, Value, W};

pub(in crate::wasm::bytecode) fn declarations<R: Read + Seek>(
    kind: Kind,
    members: &[(u32, Member)],
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    use super::{Call, linked_methods};
    use crate::{java::classfile::PUBLIC, wasm::archive_runtime::method_metadata::Owner};
    let executable = linker.builtin_instance(kind.builtin());
    let array = linker
        .classes
        .load(&format!("[L{};", kind.builtin().name()))?;
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let class_name =
        documents::virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let hash = documents::virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    let (owner, call) = match kind {
        Kind::Method => (Owner::Method, Some(Call::Invoke)),
        Kind::Constructor => (Owner::Constructor, Some(Call::Construct)),
        Kind::Field => (Owner::Field, None),
    };
    let mut emit = |public: bool, code: &mut Vec<W<'static>>| {
        let mut count = 0;
        for (id, member) in members {
            if public && member.access & PUBLIC == 0 {
                continue;
            }
            if kind == Kind::Field {
                code.extend([
                    W::I32Const(0),
                    W::I32Const(*id as i32),
                    W::Call(member.owner_mirror),
                    W::Call(member.name),
                    W::Call(member.result_mirror),
                    W::I32Const(flags(member, linker)),
                ]);
            } else {
                code.extend(fields(*id, member, parameters, linker));
            }
            code.extend([
                W::Call(member.owner_mirror),
                W::Call(class_name),
                W::Call(hash),
            ]);
            if kind != Kind::Constructor {
                code.extend([W::Call(member.name), W::Call(hash), W::I32Xor]);
            }
            code.push(W::StructNew(executable));
            let adapter = call.map(|call| linker.proxy_executable_adapter(*id, call));
            linked_methods::register_executable(owner, adapter, linker, code);
            code.push(W::RefCastNonNull(HeapType::Concrete(executable)));
            count += 1;
        }
        code.push(W::ArrayNewFixed {
            array_type_index: array,
            array_size: count,
        });
    };
    let mut code = Vec::new();
    if members
        .iter()
        .any(|(_, member)| member.access & PUBLIC == 0)
    {
        code.extend([W::LocalGet(0), W::If(wasm_encoder::BlockType::Empty)]);
        emit(true, &mut code);
        code.extend([W::Return, W::End]);
    }
    emit(false, &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Int],
            result: Some(Value::Ref(array)),
        },
        Body::new([], code),
    ))
}

pub(in crate::wasm::bytecode) fn cached<R: Read + Seek>(
    id: u32,
    member: &Member,
    adapter: Option<u32>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let global = linker.global(Value::Ref(method));
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let fields = fields(id, member, parameters, linker).chain([W::I32Const(member.hash_code())]);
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

fn fields<'a, R: Read + Seek>(
    id: u32,
    member: &'a Member,
    parameters: u32,
    linker: &Linker<R>,
) -> impl Iterator<Item = W<'static>> + use<'a, R> {
    // The member ID is local to the image that created the cached Method.
    [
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
        W::I32Const(flags(member, linker)),
    ])
}

fn flags<R: Read + Seek>(member: &Member, linker: &Linker<R>) -> i32 {
    i32::from(member.access)
        | (i32::from(member.owner_major) << DECLARING_CLASS_MAJOR_SHIFT)
        | (i32::from(linker.classes.access(member.owner) & crate::java::classfile::PUBLIC != 0)
            * PUBLIC_DECLARING_CLASS)
}

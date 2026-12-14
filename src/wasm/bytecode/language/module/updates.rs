//! Caller-sensitive changes to the running module graph. Descriptors stay immutable.
use super::*;
use crate::wasm::{
    archive_runtime::module_access::{ILLEGAL_CALLER, UNKNOWN_PACKAGE},
    bytecode::{Body, Signature, Value, documents::virtual_call, exceptions, language, resource},
};

const MODULE: Builtin = Builtin::Language(language::Class::Module);

pub(in crate::wasm::bytecode) fn operation(method: &MethodRef) -> Option<Update> {
    if method.class != MODULE.name() || !method.name.starts_with("add") {
        return None;
    }
    match language::Method::find(MODULE, &method.name, &method.descriptor)? {
        language::Method::ModuleUpdate(op) => Some(op),
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn signature<R: Read + Seek>(
    op: Update,
    linker: &mut Linker<R>,
) -> Signature {
    let module = Value::Ref(linker.classes.load_builtin(MODULE));
    let params = match op {
        Update::Read => vec![module, module],
        Update::Use => vec![
            module,
            Value::Ref(linker.classes.load_builtin(Builtin::Class)),
        ],
        _ => vec![module, Value::Ref(linker.runtime_string()), module],
    };
    Signature {
        params,
        result: Some(module),
    }
}

pub(in crate::wasm::bytecode) fn update<R: Read + Seek>(
    op: Update,
    caller: Option<u32>,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let package = matches!(op, Update::Export | Update::Open);
    let actor = if package { 3 } else { 2 };
    let status = actor + 1;
    nonnull(0, linker, &mut code);
    if package {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word("package is null", linker)),
            &mut code,
        );
        code.push(W::End);
        nonnull(2, linker, &mut code);
        resource::packages::remap_package(linker, &mut code);
    } else {
        nonnull(1, linker, &mut code);
    }
    if let Some(caller) = caller {
        let mirror = linker.classes.load_builtin(Builtin::Class);
        code.extend([
            W::Call(linker.class_mirror(caller).1),
            W::RefCastNonNull(HeapType::Concrete(mirror)),
            W::StructGet {
                struct_type_index: mirror,
                field_index: resource::lookup::MODULE,
            },
            W::LocalSet(actor),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(STRUCT),
        W::LocalGet(actor),
        W::RefCastNullable(STRUCT),
        W::LocalGet(1),
        W::RefCastNonNull(STRUCT),
    ]);
    if package {
        code.extend([W::LocalGet(2), W::RefCastNonNull(STRUCT)]);
    } else {
        code.push(W::RefNull(STRUCT));
    }
    code.extend([
        W::I32Const(op as i32),
        W::Call(linker.import(Import::UpdateModule)),
        W::LocalTee(status),
        W::I32Const(ILLEGAL_CALLER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let text = virtual_call(MODULE, "toString", "()Ljava/lang/String;", linker)?;
    let caller_text = [
        W::LocalGet(actor),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(actor),
        W::Call(text),
        W::End,
    ];
    if matches!(op, Update::Open) {
        code.extend([
            W::LocalGet(1),
            W::Call(concat::word(" is not open to ", linker)),
        ]);
        code.extend(caller_text);
    } else {
        code.extend(caller_text);
        code.extend([
            W::Call(concat::word(" != ", linker)),
            W::LocalGet(0),
            W::Call(text),
        ]);
    }
    code.extend([W::Call(linker.concatenate_strings(3)), W::LocalSet(actor)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalCallerException),
        W::LocalGet(actor),
        &mut code,
    );
    code.push(W::End);
    if package {
        code.extend([
            W::LocalGet(status),
            W::I32Const(UNKNOWN_PACKAGE),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word("package ", linker)),
            W::LocalGet(1),
            W::Call(concat::word(" not in contents", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(actor),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(actor),
            &mut code,
        );
        code.push(W::End);
    }
    code.extend([W::LocalGet(0), W::End]);
    Ok(Body::new([PAYLOAD, ValType::I32], code))
}

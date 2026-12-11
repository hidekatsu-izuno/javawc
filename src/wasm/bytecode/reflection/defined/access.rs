//! Caller-sensitive access checks for members discovered after archive linkage.

use super::*;
use crate::java::classfile::{PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::resource::lookup;
use wasm_encoder::AbstractHeapType;

const CALLER: u32 = 0;
const OWNER: u32 = 1;
const FLAGS: u32 = 2;
const RECEIVER: u32 = 3;

pub(in crate::wasm::bytecode) fn check_method<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let method = linker.builtin_instance(Builtin::Method);
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    documents::field(
        method,
        crate::wasm::bytecode::reflection::ACCESSIBLE,
        0,
        &mut code,
    );
    code.extend([W::I32Eqz, W::If(BlockType::Empty), W::LocalGet(1)]);
    documents::field(method, super::OWNER, 0, &mut code);
    documents::field(method, super::MODIFIERS, 0, &mut code);
    code.extend([
        W::LocalGet(2),
        W::Call(linker.check_defined_member_access()),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalAccessException),
    ));
    code.extend([W::End, W::End, W::End]);
    (
        Signature {
            params: vec![Value::Ref(method), Value::Ref(class), Value::Ref(OBJECT)],
            result: None,
        },
        Body::new([], code),
    )
}

pub(in crate::wasm::bytecode) fn check<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = vec![W::LocalGet(CALLER), W::LocalGet(OWNER), W::RefEq];
    return_if(true, &mut code);
    let locals = if linker.classes.target_release() >= 9 {
        let modules = Modules {
            caller: 4,
            owner: 5,
        };
        modules.read(class, &mut code);
        modules.same(&mut code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        modules.test(class, false, linker, &mut code);
        code.push(W::I32Eqz);
        return_if(false, &mut code);
        code.push(W::End);
        vec![PAYLOAD; 2]
    } else {
        Vec::new()
    };
    flag(i32::from(PRIVATE), &mut code);
    code.push(W::If(BlockType::Empty));
    if linker.classes.target_release() >= 11 {
        code.extend([
            W::LocalGet(CALLER),
            W::LocalGet(OWNER),
            W::Call(linker.nestmates()),
        ]);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    publicly_declared(&mut code);
    return_if(true, &mut code);
    let loader = documents::virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    code.extend([
        W::LocalGet(CALLER),
        W::Call(loader),
        W::LocalGet(OWNER),
        W::Call(loader),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    for owner in [CALLER, OWNER] {
        documents::field(class, lookup::PACKAGE_NAME, owner, &mut code);
    }
    code.extend([
        W::Call(linker.string_equals()),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    return_if(true, &mut code);
    flag(dynamic_class::PUBLIC_DECLARING_CLASS, &mut code);
    code.push(W::I32Eqz);
    return_if(false, &mut code);
    flag(i32::from(PROTECTED), &mut code);
    code.push(W::I32Eqz);
    return_if(false, &mut code);
    code.extend([
        W::LocalGet(CALLER),
        W::LocalGet(OWNER),
        W::Call(linker.class_assignable()),
        W::I32Eqz,
    ]);
    return_if(false, &mut code);
    flag(i32::from(STATIC), &mut code);
    return_if(true, &mut code);
    let instance = documents::virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(CALLER),
        W::LocalGet(RECEIVER),
        W::Call(instance),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(class),
                Value::Ref(class),
                Value::Int,
                Value::Ref(OBJECT),
            ],
            result: Some(Value::Int),
        },
        Body::new(locals, code),
    ))
}

pub(in crate::wasm::bytecode) fn override_member<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    let modules = Modules {
        caller: 3,
        owner: 4,
    };
    modules.read(class, &mut code);
    modules.same(&mut code);
    return_if(true, &mut code);
    modules.test(class, true, linker, &mut code);
    return_if(true, &mut code);
    flag(dynamic_class::PUBLIC_DECLARING_CLASS, &mut code);
    code.push(W::I32Eqz);
    return_if(false, &mut code);
    modules.test(class, false, linker, &mut code);
    code.push(W::I32Eqz);
    return_if(false, &mut code);
    flag(i32::from(PUBLIC), &mut code);
    return_if(true, &mut code);
    let protected_static = i32::from(PROTECTED | STATIC);
    flag(protected_static, &mut code);
    code.extend([W::I32Const(protected_static), W::I32Ne]);
    return_if(false, &mut code);
    code.extend([
        W::LocalGet(CALLER),
        W::LocalGet(OWNER),
        W::Call(linker.class_assignable()),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(class), Value::Ref(class), Value::Int],
            result: Some(Value::Int),
        },
        Body::new([PAYLOAD; 2], code),
    ))
}

struct Modules {
    caller: u32,
    owner: u32,
}

impl Modules {
    fn read(&self, class: u32, code: &mut Vec<W<'static>>) {
        for (owner, module) in [(CALLER, self.caller), (OWNER, self.owner)] {
            documents::field(class, lookup::MODULE, owner, code);
            code.push(W::LocalSet(module));
        }
    }

    fn same(&self, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(self.caller), W::LocalGet(self.owner), W::RefEq]);
    }

    fn test<R: Read + Seek>(
        &self,
        class: u32,
        open: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        // Module objects can have different concrete Wasm types across images.
        let structure = HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        };
        for local in [self.owner, self.caller] {
            code.extend([W::LocalGet(local), W::RefCastNonNull(structure)]);
        }
        documents::field(class, lookup::PACKAGE_NAME, OWNER, code);
        code.extend([
            W::RefCastNonNull(structure),
            W::I32Const(i32::from(open)),
            W::Call(linker.import(Import::CheckModulePackageAccess)),
        ]);
    }
}

fn flag(bits: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(FLAGS), W::I32Const(bits), W::I32And]);
}

fn publicly_declared(code: &mut Vec<W<'static>>) {
    let public = dynamic_class::PUBLIC_DECLARING_CLASS | i32::from(PUBLIC);
    flag(public, code);
    code.extend([W::I32Const(public), W::I32Eq]);
}

fn return_if(allowed: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(i32::from(allowed)),
        W::Return,
        W::End,
    ]);
}

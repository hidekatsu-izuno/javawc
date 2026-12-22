//! Caller-sensitive access checks for members discovered after archive linkage.

use super::*;
use crate::java::classfile::{PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::archive_runtime::method_metadata::{Owner, Query};
use crate::wasm::bytecode::resource::lookup;
use wasm_encoder::AbstractHeapType;

const CALLER: u32 = 0;
const OWNER: u32 = 1;
const FLAGS: u32 = 2;
const RECEIVER: u32 = 3;

fn null_receiver<R: Read + Seek>(
    accessible: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(2),
        W::Call(linker.reflect_helper(InvokeHelper::NullReceiver { accessible })),
        W::Unreachable,
    ]);
}

pub(in crate::wasm::bytecode) fn check_executable<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let method = linker.builtin_instance(kind.builtin());
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    if kind == Kind::Method {
        documents::field(method, super::MODIFIERS, 0, &mut code);
        code.extend([
            W::I32Const(i32::from(STATIC)),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        let release = linker.classes.target_release();
        code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        // Java 8 always checks the receiver inside the accessor. From Java
        // 11 onward only suppressed access checks defer it to that point.
        if release >= 11 {
            documents::field(method, super::super::ACCESSIBLE, 0, &mut code);
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            null_receiver(false, linker, &mut code);
            code.push(W::End);
        }
        // Linked built-ins bypass the generated invocation adapter.
        documents::field(method, super::super::MEMBER_ID, 0, &mut code);
        code.extend([
            W::I32Const(dynamic_class::BUILTIN_METHOD_ID),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        null_receiver(true, linker, &mut code);
        code.extend([W::End, W::End]);
        code.push(W::End);
    }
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

pub(in crate::wasm::bytecode) fn can_access_member<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const MEMBER: u32 = 0;
    const CALLER: u32 = 1;
    const RECEIVER: u32 = 2;
    const OWNER: u32 = 3;
    const FLAGS: u32 = 4;
    const MESSAGE: u32 = 5;

    let owner = match kind {
        Kind::Method => Owner::Method,
        Kind::Constructor => Owner::Constructor,
        Kind::Field => Owner::Field,
    };
    let executable = linker.builtin_instance(kind.builtin());
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    let (owner_slot, flags_slot) = if kind == Kind::Field {
        (super::fields::OWNER, super::fields::FLAGS)
    } else {
        (super::OWNER, super::MODIFIERS)
    };
    documents::field(executable, owner_slot, MEMBER, &mut code);
    code.extend([
        W::LocalTee(OWNER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    // Linked members keep their metadata index in the originating Wasm image.
    for query in [Query::Owner, Query::Modifiers] {
        let (name, descriptor) = query.signature();
        let accessor = linker.linked_reflection_accessor(owner, name, descriptor);
        code.extend([W::LocalGet(MEMBER), W::Call(accessor)]);
        if query == Query::Owner {
            code.push(W::LocalSet(OWNER));
        }
    }
    code.push(W::Else);
    documents::field(executable, flags_slot, MEMBER, &mut code);
    code.extend([W::I32Const(0xffff), W::I32And, W::End, W::LocalSet(FLAGS)]);

    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let (name, descriptor) = Query::Text.signature();
    let describe = linker.linked_reflection_accessor(owner, name, descriptor);
    let concat = linker.concatenate_strings(2);
    let throw = |prefix, value, display, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        code.extend([
            W::Call(super::super::super::concat::word(prefix, linker)),
            W::LocalGet(value),
            W::Call(display),
            W::Call(concat),
            W::LocalSet(MESSAGE),
        ]);
        exceptions::throw_new_with_message(illegal, W::LocalGet(MESSAGE), code);
    };
    if kind != Kind::Constructor {
        let instance = documents::virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            linker,
        )?;
        code.extend([
            W::LocalGet(FLAGS),
            W::I32Const(i32::from(STATIC)),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(RECEIVER),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        throw("null object for ", MEMBER, describe, linker, &mut code);
        code.extend([
            W::End,
            W::LocalGet(OWNER),
            W::LocalGet(RECEIVER),
            W::Call(instance),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        let name =
            documents::virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
        throw(
            "object is not an instance of ",
            OWNER,
            name,
            linker,
            &mut code,
        );
        code.extend([W::End, W::Else]);
    }
    code.extend([
        W::LocalGet(RECEIVER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw("non-null object for ", MEMBER, describe, linker, &mut code);
    code.push(W::End);
    if kind != Kind::Constructor {
        code.push(W::End);
    }

    documents::field(executable, super::super::ACCESSIBLE, MEMBER, &mut code);
    return_if(true, &mut code);
    code.extend([W::LocalGet(CALLER), W::LocalGet(OWNER), W::LocalGet(FLAGS)]);
    public_declaring_class(class, OWNER, dynamic_class::MIRROR_FLAGS, &mut code);
    code.extend([
        W::I32Or,
        W::LocalGet(RECEIVER),
        W::Call(linker.check_defined_member_access()),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![
                Value::Ref(executable),
                Value::Ref(class),
                Value::Ref(OBJECT),
            ],
            result: Some(Value::Int),
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn override_reflective_member<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    check: u32,
) -> (Signature, Body) {
    let builtin = kind.builtin();
    let owner = Owner::of(builtin.name()).expect("reflective member");
    let member = linker.builtin_instance(builtin);
    let class = linker.builtin_instance(Builtin::Class);
    let (name, descriptor) = Query::Owner.signature();
    let get_owner = linker.linked_reflection_accessor(owner, name, descriptor);
    let (name, descriptor) = Query::Modifiers.signature();
    let get_flags = linker.linked_reflection_accessor(owner, name, descriptor);
    let mut code = vec![
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(get_owner),
        W::LocalTee(3),
        W::LocalGet(0),
        W::Call(get_flags),
    ];
    public_declaring_class(class, 3, dynamic_class::MIRROR_MODIFIERS, &mut code);
    code.extend([W::I32Or, W::Call(check)]);
    if kind == Kind::Constructor {
        // Even an opened java.lang package cannot enable Class construction.
        code.push(W::I32Eqz);
        return_if(false, &mut code);
        code.extend([
            W::LocalGet(3),
            W::Call(linker.class_mirror(class).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(2),
        ]);
        return_if(false, &mut code);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::SecurityException),
        ));
        code.extend([W::End, W::I32Const(1)]);
    }
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(member), Value::Ref(class), Value::Int],
            result: Some(Value::Int),
        },
        Body::new([PAYLOAD], code),
    )
}

fn public_declaring_class(class: u32, owner: u32, slot: u32, code: &mut Vec<W<'static>>) {
    documents::field(class, slot, owner, code);
    code.extend([
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::I32Const(dynamic_class::PUBLIC_DECLARING_CLASS),
        W::I32Mul,
    ]);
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
        modules.test(class, false, linker, &mut code)?;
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
    code.extend([
        W::LocalGet(modules.caller),
        W::Call(linker.class_mirror(OBJECT).1),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: lookup::MODULE,
        },
        W::RefEq,
    ]);
    return_if(true, &mut code);
    modules.test(class, true, linker, &mut code)?;
    return_if(true, &mut code);
    flag(dynamic_class::PUBLIC_DECLARING_CLASS, &mut code);
    code.push(W::I32Eqz);
    return_if(false, &mut code);
    modules.test(class, false, linker, &mut code)?;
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
    ) -> Result<()> {
        use crate::wasm::bytecode::language;
        // Child layers keep exports and controller grants in the guest. The
        // host catalogue only knows the boot graph and dynamic proxy modules.
        let module = Builtin::Language(language::Class::Module);
        let ty = linker.classes.load_builtin(module);
        code.extend([
            W::LocalGet(self.owner),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        documents::field(ty, language::module::LAYER, self.owner, code);
        code.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::Else,
            W::I32Const(0),
            W::End,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(self.owner),
        ]);
        documents::field(class, lookup::PACKAGE_NAME, OWNER, code);
        code.extend([
            W::LocalGet(self.caller),
            W::Call(documents::virtual_call(
                module,
                if open { "isOpen" } else { "isExported" },
                "(Ljava/lang/String;Ljava/lang/Module;)Z",
                linker,
            )?),
            W::Else,
        ]);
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
            W::End,
        ]);
        Ok(())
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

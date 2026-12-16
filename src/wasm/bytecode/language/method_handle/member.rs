//! Method resolution and access checks precede publication of the handle.
//! The accessible Method or Constructor mirror is retained only by the handle.
use super::super::var_handle::fields::policy;
use super::*;
use crate::wasm::bytecode::{
    exceptions::{self, TAG},
    reflection::ACCESSIBLE,
};

pub(in crate::wasm::bytecode) const FIND: &str = "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
const CLASS: &str = "()Ljava/lang/Class;";
pub(in crate::wasm::bytecode) const LOOKUP: &str =
    "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;";
pub(in crate::wasm::bytecode) const FIND_CONSTRUCTOR: &str =
    "(Ljava/lang/Class;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
pub(in crate::wasm::bytecode) const CONSTRUCTOR_LOOKUP: &str =
    "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;";
pub(super) const SPECIAL_METHOD: i32 = 4;
pub(super) const CONSTRUCTOR: i32 = 5;
pub(super) const STATIC_METHOD: i32 = 2;
pub(super) const VIRTUAL_METHOD: i32 = 3;

pub(in crate::wasm::bytecode) fn find<R: Read + Seek>(
    lookup: u32,
    is_static: bool,
    scoped: Option<(u32, u32)>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (member, flags, owner, receiver, temp) = (4, 5, 6, 7, 8);
    for arg in 0..=3 {
        nonnull(arg, linker, code);
    }
    let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];
    locals.extend(policy::reference_access(lookup, temp, linker, code)?);
    let params = virtual_call(
        method_type::BUILTIN,
        "parameterArray",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let (declared, public) = match scoped {
        Some(methods) => methods,
        None => (
            virtual_call(Builtin::Class, "getDeclaredMethod", LOOKUP, linker)?,
            virtual_call(Builtin::Class, "getMethod", LOOKUP, linker)?,
        ),
    };
    code.extend([
        W::LocalGet(3),
        W::Call(params),
        W::LocalSet(temp),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(temp),
        W::Call(declared),
        W::LocalSet(member),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(member),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            linker.exception(Builtin::NoSuchMethodException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(member),
        W::Throw(TAG),
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(temp),
        W::Call(public),
        W::LocalSet(member),
        W::End,
        W::LocalGet(member),
        W::Call(virtual_call(
            Builtin::Method,
            "getReturnType",
            CLASS,
            linker,
        )?),
        W::LocalGet(3),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            CLASS,
            linker,
        )?),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchMethodException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(member),
        W::Call(virtual_call(
            Builtin::Method,
            "getModifiers",
            "()I",
            linker,
        )?),
        W::LocalTee(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::I32Eqz,
        W::I32Const(i32::from(!is_static)),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalAccessException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(member),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            CLASS,
            linker,
        )?),
        W::LocalSet(owner),
        W::LocalGet(1),
        W::LocalSet(receiver),
    ]);
    policy::member_access(
        [flags, owner, receiver, temp],
        is_static,
        None,
        linker,
        code,
    )?;
    grant_access(member, linker, code);
    finish_method(is_static, linker, code)?;
    Ok(locals)
}

// Both find* and unreflect use the same type, member and receiver slots.
pub(super) fn finish_method<R: Read + Seek>(
    is_static: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (member, flags, receiver, temp) = (4, 5, 7, 8);
    code.extend([W::LocalGet(3)]);
    if !is_static {
        code.extend([
            W::I32Const(0),
            W::LocalGet(receiver),
            W::ArrayNewFixed {
                array_type_index: linker.classes.load("[Ljava/lang/Class;")?,
                array_size: 1,
            },
            W::Call(virtual_call(
                method_type::BUILTIN,
                "insertParameterTypes",
                "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                linker,
            )?),
        ]);
    }
    code.extend([
        W::LocalGet(member),
        W::I32Const(if is_static {
            STATIC_METHOD
        } else {
            VIRTUAL_METHOD
        }),
    ]);
    varargs::finish_member(flags, temp, linker, code);
    Ok(())
}

pub(super) fn grant_access<R: Read + Seek>(
    member: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let accessible = linker.classes.load_builtin(Builtin::AccessibleObject);
    code.extend([
        W::LocalGet(member),
        cast(accessible),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: accessible,
            field_index: ACCESSIBLE,
        },
    ]);
}

pub(in crate::wasm::bytecode) fn constructor<R: Read + Seek>(
    lookup: u32,
    scoped: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (member, flags, temp) = (3, 4, 8);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::Call(concat::word("no constructor for array class: ", linker)),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(temp),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NoSuchMethodException),
        W::LocalGet(temp),
        code,
    );
    code.push(W::End);
    nonnull(2, linker, code);
    let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD];
    locals.extend(policy::reference_access(lookup, temp, linker, code)?);
    let declared = match scoped {
        Some(search) => search,
        None => virtual_call(
            Builtin::Class,
            "getDeclaredConstructor",
            CONSTRUCTOR_LOOKUP,
            linker,
        )?,
    };
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            CLASS,
            linker,
        )?),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchMethodException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterArray",
            "()[Ljava/lang/Class;",
            linker,
        )?),
        W::Call(declared),
        W::LocalTee(member),
        W::Call(virtual_call(
            Builtin::ReflectConstructor,
            "getModifiers",
            "()I",
            linker,
        )?),
        W::LocalSet(flags),
    ]);
    policy::member_access([flags, 1, 7, temp], true, None, linker, code)?;
    grant_access(member, linker, code);
    linker.enable_constructor_handles()?;
    // The symbolic <init> descriptor returns void. Invocation returns a new
    // instance and takes only the constructor parameters, with no receiver.
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(member),
        W::I32Const(CONSTRUCTOR),
    ]);
    varargs::finish_member(flags, temp, linker, code);
    Ok(locals)
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(STATIC_METHOD),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    field(class, KIND, 0, code);
    code.extend([W::I32Const(VIRTUAL_METHOD), W::I32GeS]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(SPECIAL_METHOD),
        W::I32LeS,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(3),
    ]);
    nonnull(3, linker, code);
    // The leading receiver isn't part of Method.invoke's argument array.
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(4),
        W::ArrayNewDefault(array),
        W::LocalTee(2),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::I32Const(1),
        W::LocalGet(4),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(2),
        W::LocalSet(1),
        W::End,
    ]);
    exceptions::open_catch(code);
    field(class, KIND, 0, code);
    code.extend([W::I32Const(CONSTRUCTOR), W::I32Eq, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(linker.constructor_handle_dispatch()),
        W::Return,
        W::End,
    ]);
    if linker.handle_features.defined_special || linker.handle_features.conflicting_special {
        special::is_conflict(class, 0, code);
        code.push(W::If(BlockType::Empty));
        throw(Builtin::IncompatibleClassChangeError, linker, code);
        code.push(W::End);
    }
    if linker.handle_features.defined_special {
        field(class, KIND, 0, code);
        code.extend([
            W::I32Const(SPECIAL_METHOD),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, TARGET, 0, code);
        code.extend([
            W::LocalGet(3),
            W::LocalGet(1),
            W::Call(linker.invoke_defined_special()),
            W::Return,
            W::End,
        ]);
    }
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Method,
            "invoke",
            "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            linker.exception(Builtin::InvocationTargetException),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            linker,
        )?),
        W::Throw(TAG),
        W::End,
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

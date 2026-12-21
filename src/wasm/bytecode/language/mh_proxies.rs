//! java.lang.invoke.MethodHandleProxies backed by Proxy + a dedicated
//! InvocationHandler (javawc/internal/MethodHandleProxyHandler).
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    boxing::Primitive,
    classes::OBJECT,
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};

use super::{Class, method_handle, method_type};

pub(super) const OWNER: Builtin = Builtin::Language(Class::MethodHandleProxies);
pub(in crate::wasm::bytecode) const HANDLER: Builtin =
    Builtin::Language(Class::MethodHandleProxyHandler);

// MethodHandleProxyHandler fields: 0 = intfc (Class<?>), 1 = target (MethodHandle), 2 = samName (String)
const INTFC: u32 = 0;
const TARGET: u32 = 1;
const SAM_NAME: u32 = 2;
pub(in crate::wasm::bytecode) const HANDLER_FIELDS: &[ValType] = &[PAYLOAD; 3];

const AS_INTERFACE: &str = "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandle;)Ljava/lang/Object;";
const IS_WRAPPER: &str = "(Ljava/lang/Object;)Z";
const WRAPPER_TARGET: &str = "(Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;";
const WRAPPER_TYPE: &str = "(Ljava/lang/Object;)Ljava/lang/Class;";
const INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    AsInterfaceInstance,
    IsWrapperInstance,
    WrapperInstanceTarget,
    WrapperInstanceType,
    HandlerInvoke,
}

impl Method {
    const METHODS: &[(Builtin, &str, &str, Self)] = &[
        (
            OWNER,
            "asInterfaceInstance",
            AS_INTERFACE,
            Self::AsInterfaceInstance,
        ),
        (
            OWNER,
            "isWrapperInstance",
            IS_WRAPPER,
            Self::IsWrapperInstance,
        ),
        (
            OWNER,
            "wrapperInstanceTarget",
            WRAPPER_TARGET,
            Self::WrapperInstanceTarget,
        ),
        (
            OWNER,
            "wrapperInstanceType",
            WRAPPER_TYPE,
            Self::WrapperInstanceType,
        ),
        (HANDLER, "invoke", INVOKE, Self::HandlerInvoke),
    ];

    pub(super) fn find(owner: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(b, n, d, m)| ((b, n, d) == (owner, name, descriptor)).then_some(m))
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .filter_map(move |&(b, n, d, _)| (b == owner).then_some((n, d)))
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::HandlerInvoke => 0,
            _ => STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::AsInterfaceInstance => as_interface_instance(class, linker, code),
            Self::IsWrapperInstance => is_wrapper_instance(class, linker, code),
            Self::WrapperInstanceTarget => wrapper_field(class, TARGET, linker, code),
            Self::WrapperInstanceType => wrapper_field(class, INTFC, linker, code),
            Self::HandlerInvoke => handler_invoke(class, linker, code),
        }
    }
}

fn reject_iae<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::If(BlockType::Empty),
        W::Call(concat::word(&format!("{message}: "), linker)),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(0),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn as_interface_instance<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = intfc (Class<?>), 1 = target (MethodHandle)
    const METHODS: u32 = 2;
    const LEN: u32 = 3;
    const IDX: u32 = 4;
    const M: u32 = 5;
    const NAME: u32 = 6;
    const PARAMS: u32 = 7;
    const SAM: u32 = 8;
    const HANDLER_OBJ: u32 = 9;

    let method_array = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;

    let get_methods = virtual_call(
        Builtin::Class,
        "getMethods",
        "()[Ljava/lang/reflect/Method;",
        linker,
    )?;
    let get_mods = virtual_call(Builtin::Class, "getModifiers", "()I", linker)?;
    let m_mods = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let m_name = virtual_call(Builtin::Method, "getName", TEXT, linker)?;
    let m_params = virtual_call(
        Builtin::Method,
        "getParameterTypes",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let m_ret = virtual_call(Builtin::Method, "getReturnType", CLASS, linker)?;
    let mt_factory = static_call(
        class,
        method_type::BUILTIN,
        "methodType",
        "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let as_type = virtual_call(
        method_handle::HANDLE,
        "asType",
        "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;

    nonnull(0, linker, code);

    // Must be a public, non-sealed interface.
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::I32Eqz,
        W::LocalGet(0),
        W::Call(get_mods),
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::I32Eqz,
        W::I32Or,
    ]);
    reject_iae("not a public interface", linker, code)?;
    for (since, method, message) in [
        (17, "isSealed", "a sealed interface"),
        (22, "isHidden", "a hidden interface"),
    ] {
        if linker.classes.target_release() >= since {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Class, method, "()Z", linker)?),
            ]);
            reject_iae(message, linker, code)?;
        }
    }
    nonnull(1, linker, code);

    // Scan public methods of intfc to find unique abstract non-Object method name
    // and eagerly check target.asType(mType) for every abstract method.
    code.extend([
        W::LocalGet(0),
        W::Call(get_methods),
        W::LocalTee(METHODS),
        cast(method_array),
        W::ArrayLen,
        W::LocalSet(LEN),
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(METHODS),
        cast(method_array),
        W::LocalGet(IDX),
        W::ArrayGet(method_array),
        W::LocalTee(M),
        W::Call(m_mods),
        W::I32Const(i32::from(ABSTRACT)),
        W::I32And,
        W::If(BlockType::Empty),
        // Skip Object methods: toString(), hashCode(), equals(Object)
        W::LocalGet(M),
        W::Call(m_name),
        W::LocalSet(NAME),
        W::LocalGet(M),
        W::Call(m_params),
        W::LocalSet(PARAMS),
        W::Block(BlockType::Empty),
        W::LocalGet(PARAMS),
        cast(class_array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(concat::word("toString", linker)),
        W::Call(linker.string_equals()),
        W::BrIf(1),
        W::LocalGet(NAME),
        W::Call(concat::word("hashCode", linker)),
        W::Call(linker.string_equals()),
        W::BrIf(1),
        W::End,
        W::LocalGet(PARAMS),
        cast(class_array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(concat::word("equals", linker)),
        W::Call(linker.string_equals()),
        W::LocalGet(PARAMS),
        cast(class_array),
        W::I32Const(0),
        W::ArrayGet(class_array),
        W::Call(linker.class_mirror(OBJECT).1),
        W::RefEq,
        W::I32And,
        W::BrIf(1),
        W::End,
        // Abstract non-Object method: check unique name
        W::LocalGet(SAM),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::LocalSet(SAM),
        W::Else,
        W::LocalGet(SAM),
        W::LocalGet(NAME),
        W::Call(linker.string_equals()),
        W::I32Eqz,
    ]);
    reject_iae("not a single-method interface", linker, code)?;
    code.extend([
        W::End,
        // Eagerly check target.asType(MethodType.methodType(m.getReturnType(), m.getParameterTypes()))
        W::LocalGet(1),
        W::LocalGet(M),
        W::Call(m_ret),
        W::LocalGet(PARAMS),
        W::Call(mt_factory),
        W::Call(as_type),
        W::Drop,
        W::End,
        W::End,
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SAM),
        W::RefIsNull,
    ]);
    reject_iae("not a single-method interface", linker, code)?;

    // Construct MethodHandleProxyHandler and return Proxy.newProxyInstance
    let new_proxy = static_call(
        class,
        Builtin::Proxy,
        "newProxyInstance",
        "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(SAM),
    ]);
    register_handler(HANDLER, HANDLER_OBJ, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            linker,
        )?),
        W::LocalGet(0),
        W::ArrayNewFixed {
            array_type_index: class_array,
            array_size: 1,
        },
        W::LocalGet(HANDLER_OBJ),
        W::Call(new_proxy),
    ]);

    Ok(vec![
        PAYLOAD,      // 2 METHODS
        ValType::I32, // 3 LEN
        ValType::I32, // 4 IDX
        PAYLOAD,      // 5 M
        PAYLOAD,      // 6 NAME
        PAYLOAD,      // 7 PARAMS
        PAYLOAD,      // 8 SAM
        PAYLOAD,      // 9 HANDLER_OBJ
    ])
}

fn is_wrapper_instance<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handler_cls = linker.classes.load_builtin(HANDLER);
    let is_proxy = static_call(
        class,
        Builtin::Proxy,
        "isProxyClass",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    let get_handler = static_call(
        class,
        Builtin::Proxy,
        "getInvocationHandler",
        "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(is_proxy),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(get_handler),
        W::RefTestNonNull(HeapType::Concrete(handler_cls)),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(vec![])
}

fn wrapper_field<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handler_cls = linker.classes.load_builtin(HANDLER);
    let is_proxy = static_call(
        class,
        Builtin::Proxy,
        "isProxyClass",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    let get_handler = static_call(
        class,
        Builtin::Proxy,
        "getInvocationHandler",
        "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(is_proxy),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(get_handler),
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(handler_cls)),
        W::If(BlockType::Empty),
    ]);
    field(handler_cls, slot, 1, code);
    code.extend([W::Return, W::End, W::End, W::End]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("not a wrapper instance", linker)),
        code,
    );
    Ok(vec![PAYLOAD])
}

/// Shared helper for proxy InvocationHandlers: handle Object.equals/hashCode/toString
/// with identity semantics. Returns from the enclosing function if `method` is declared
/// on `java.lang.Object`.
pub(super) fn emit_object_method_dispatch<R: Read + Seek>(
    class: u32,
    proxy: u32,
    method: u32,
    args: u32,
    name_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let obj_array = linker.classes.load("[Ljava/lang/Object;")?;
    let declaring = virtual_call(Builtin::Method, "getDeclaringClass", CLASS, linker)?;
    let m_name = virtual_call(Builtin::Method, "getName", TEXT, linker)?;
    let id_hash = static_call(
        class,
        Builtin::System,
        "identityHashCode",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    let to_hex = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toHexString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let get_name = virtual_call(Builtin::Class, "getName", TEXT, linker)?;

    code.extend([
        W::LocalGet(method),
        W::Call(declaring),
        W::Call(linker.class_mirror(OBJECT).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(method),
        W::Call(m_name),
        W::LocalTee(name_local),
        W::Call(concat::word("equals", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(proxy),
        W::LocalGet(args),
        cast(obj_array),
        W::I32Const(0),
        W::ArrayGet(obj_array),
        W::RefEq,
        W::Call(linker.wrapper_factory(Primitive::Boolean)),
        W::Return,
        W::End,
        W::LocalGet(name_local),
        W::Call(concat::word("hashCode", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(proxy),
        W::Call(id_hash),
        W::Call(linker.wrapper_factory(Primitive::Int)),
        W::Return,
        W::End,
        // toString: proxy.getClass().getName() + "@" + Integer.toHexString(identityHashCode(proxy))
        W::LocalGet(proxy),
        W::Call(linker.object_class_function()),
        W::Call(get_name),
        W::Call(concat::word("@", linker)),
        W::LocalGet(proxy),
        W::Call(id_hash),
        W::Call(to_hex),
        W::Call(linker.concatenate_strings(3)),
        W::Return,
        W::End,
    ]);
    Ok(())
}

/// Default methods predate the public InvocationHandler.invokeDefault API.
/// Use the same internal dispatch on all supported releases.
pub(super) fn emit_default_method_dispatch<R: Read + Seek>(
    class: u32,
    proxy: u32,
    method: u32,
    args: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(method),
        W::Call(virtual_call(Builtin::Method, "isDefault", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(proxy),
        W::LocalGet(method),
        W::LocalGet(args),
        W::Call(linker.handle_proxy_default(class)),
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn handler_invoke<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = this, 1 = proxy, 2 = method, 3 = args
    const NAME: u32 = 4;

    let obj_array = linker.classes.load("[Ljava/lang/Object;")?;
    let m_name = virtual_call(Builtin::Method, "getName", TEXT, linker)?;
    let m_ret = virtual_call(Builtin::Method, "getReturnType", CLASS, linker)?;
    let m_params = virtual_call(
        Builtin::Method,
        "getParameterTypes",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let mt_factory = static_call(
        class,
        method_type::BUILTIN,
        "methodType",
        "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let as_type = virtual_call(
        method_handle::HANDLE,
        "asType",
        "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let invoke_args = virtual_call(
        method_handle::HANDLE,
        "invokeWithArguments",
        "([Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;

    emit_object_method_dispatch(class, 1, 2, 3, NAME, linker, code)?;
    emit_default_method_dispatch(class, 1, 2, 3, linker, code)?;

    // Check if method.getName().equals(this.samName)
    code.extend([W::LocalGet(2), W::Call(m_name)]);
    field(class, SAM_NAME, 0, code);
    code.extend([W::Call(linker.string_equals()), W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(2),
        W::Call(m_ret),
        W::LocalGet(2),
        W::Call(m_params),
        W::Call(mt_factory),
        W::Call(as_type),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::ArrayNewDefault(obj_array),
        W::Else,
        W::LocalGet(3),
        W::End,
        W::Call(invoke_args),
        W::Return,
        W::End,
    ]);

    throw(Builtin::UnsupportedOperationException, linker, code);
    Ok(vec![PAYLOAD])
}

/// Keep callbacks in the Wasm image that owns the target method handle.
pub(super) fn register_handler<R: Read + Seek>(
    handler: Builtin,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let handler_cls = linker.builtin_instance(handler);
    code.extend([W::StructNew(handler_cls), W::LocalTee(local)]);
    super::super::proxy::register_handler_origin(handler, linker, code);
}

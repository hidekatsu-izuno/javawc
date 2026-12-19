//! Runtime java.lang.invoke.LambdaMetafactory (metafactory & altMetafactory),
//! backed by dynamic Proxy + javawc/internal/LambdaProxyHandler.
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PRIVATE, STATIC, VARARGS};
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    reflection::Type,
};

use super::{Class, lookup, method_handle, method_type, mh_proxies};

pub(super) const OWNER: Builtin = Builtin::Language(Class::LambdaMetafactory);
pub(super) const HANDLER: Builtin = Builtin::Language(Class::LambdaProxyHandler);

// LambdaProxyHandler fields: 0 = samName (String), 1 = boundTarget (MethodHandle)
const SAM_NAME: u32 = 0;
const BOUND_TARGET: u32 = 1;
pub(in crate::wasm::bytecode) const HANDLER_FIELDS: &[ValType] = &[PAYLOAD; 2];

const META_DESC: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
const ALT_DESC: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;";
const INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const VOID: Type = Type::Primitive(Primitive::Void);

const FLAG_SERIALIZABLE: i32 = 1;
const FLAG_MARKERS: i32 = 2;
const FLAG_BRIDGES: i32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Metafactory,
    AltMetafactory,
    HandlerInvoke,
}

impl Method {
    const METHODS: &[(Builtin, &str, &str, Self)] = &[
        (OWNER, "metafactory", META_DESC, Self::Metafactory),
        (OWNER, "altMetafactory", ALT_DESC, Self::AltMetafactory),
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
            Self::Metafactory => STATIC,
            Self::AltMetafactory => STATIC | VARARGS,
            Self::HandlerInvoke => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Metafactory => emit_metafactory(class, linker, code),
            Self::AltMetafactory => emit_alt_metafactory(class, linker, code),
            Self::HandlerInvoke => emit_handler_invoke(class, linker, code),
        }
    }
}

fn reject_lce<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::LambdaConversionException),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn reject_iae<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn emit_metafactory<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0=caller, 1=name, 2=factoryType, 3=samType, 4=impl, 5=dynType
    for arg in 0..=5 {
        nonnull(arg, linker, code);
    }
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::LocalGet(5),
        W::I32Const(0),
        W::Call(linker.wrapper_factory(Primitive::Int)),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 4,
        },
        W::Call(static_call(class, OWNER, "altMetafactory", ALT_DESC, linker)?),
    ]);
    Ok(vec![])
}

/// Extract `args[pos]` checking bounds and type `expected`, storing in `dest` and advancing `pos`.
fn extract_arg<R: Read + Seek>(
    args: u32,
    pos: u32,
    len: u32,
    expected: u32,
    dest: u32,
    storage: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(pos), W::LocalGet(len), W::I32GeU]);
    reject_iae("missing argument", linker, code);
    code.extend([
        W::LocalGet(args),
        cast(storage),
        W::LocalGet(pos),
        W::ArrayGet(storage),
        W::LocalSet(dest),
        W::LocalGet(pos),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(pos),
    ]);
    nonnull(dest, linker, code);
    code.push(W::LocalGet(dest));
    linker.type_test(expected, code);
    code.push(W::I32Eqz);
    reject_iae("argument has wrong type", linker, code);
}

fn emit_alt_metafactory<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0=caller, 1=interfaceMethodName, 2=factoryType, 3=args (Object[])
    const LEN: u32 = 4;
    const POS: u32 = 5;
    const SAM_TYPE: u32 = 6;
    const IMPL: u32 = 7;
    const DYN_TYPE: u32 = 8;
    const FLAGS: u32 = 9;
    const TEMP: u32 = 10;
    const TARGET_IFACE: u32 = 11;
    const IFACES: u32 = 12;
    const IFACE_COUNT: u32 = 13;
    const COUNT: u32 = 14;
    const IDX: u32 = 15;
    const J: u32 = 16;
    const DUP: u32 = 17;
    const LOADER: u32 = 18;
    const ADAPTED_IMPL: u32 = 19;
    const FINAL_IFACES: u32 = 20;

    linker.handle_features.lambda_factory = true;

    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    let mt_cls = linker.classes.load_builtin(method_type::BUILTIN);
    let mh_cls = linker.classes.load_builtin(method_handle::HANDLE);
    let int_cls = linker.classes.load_builtin(Builtin::Wrapper(Primitive::Int));
    let cls_cls = linker.classes.load_builtin(Builtin::Class);
    let serializable = linker.classes.load_builtin(Builtin::Serializable);
    let handler_cls = linker.builtin_instance(HANDLER);
    let ccs_cls = linker.builtin_instance(Builtin::Language(Class::ConstantCallSite));
    let mh_inst = linker.builtin_instance(method_handle::HANDLE);
    let wmte = linker.exception(Builtin::WrongMethodTypeException);

    let pcount = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let rtype = virtual_call(method_type::BUILTIN, "returnType", CLASS, linker)?;
    let parray = virtual_call(
        method_type::BUILTIN,
        "parameterArray",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let insert_params = virtual_call(
        method_type::BUILTIN,
        "insertParameterTypes",
        "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let mh_type = virtual_call(
        method_handle::HANDLE,
        "type",
        "()Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let mh_varargs = virtual_call(method_handle::HANDLE, "isVarargsCollector", "()Z", linker)?;
    let mh_as_type = virtual_call(
        method_handle::HANDLE,
        "asType",
        "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let is_iface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
    let get_loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let new_proxy = static_call(
        class,
        Builtin::Proxy,
        "newProxyInstance",
        "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
        linker,
    )?;
    let constant_mh = static_call(
        class,
        Builtin::Language(Class::MethodHandles),
        "constant",
        "(Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;

    for arg in 0..=3 {
        nonnull(arg, linker, code);
    }

    // Caller must have full privilege access (PRIVATE lookup mode).
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(lookup::BUILTIN, "lookupModes", "()I", linker)?),
        W::I32Const(i32::from(PRIVATE)),
        W::I32And,
        W::I32Eqz,
    ]);
    reject_lce("Invalid caller", linker, code);

    // Extract mandatory args: samType, impl, dynType, flags.
    code.extend([
        W::LocalGet(3),
        cast(storage),
        W::ArrayLen,
        W::LocalSet(LEN),
        W::I32Const(0),
        W::LocalSet(POS),
    ]);
    extract_arg(3, POS, LEN, mt_cls, SAM_TYPE, storage, linker, code);
    extract_arg(3, POS, LEN, mh_cls, IMPL, storage, linker, code);
    extract_arg(3, POS, LEN, mt_cls, DYN_TYPE, storage, linker, code);
    extract_arg(3, POS, LEN, int_cls, TEMP, storage, linker, code);
    field(int_cls, 0, TEMP, code);
    code.push(W::LocalSet(FLAGS));

    // Validate target functional interface = factoryType.returnType()
    code.extend([
        W::LocalGet(2),
        W::Call(rtype),
        W::LocalTee(TARGET_IFACE),
        W::Call(is_iface),
        W::I32Eqz,
    ]);
    reject_lce("Return type is not an interface", linker, code);

    // Allocate upper-bound interface buffer: 1 (target) + 1 (Serializable) + LEN (max markers)
    code.extend([
        W::LocalGet(LEN),
        W::I32Const(2),
        W::I32Add,
        W::ArrayNewDefault(class_array),
        W::LocalTee(IFACES),
        cast(class_array),
        W::I32Const(0),
        W::LocalGet(TARGET_IFACE),
        W::ArraySet(class_array),
        W::I32Const(1),
        W::LocalSet(IFACE_COUNT),
    ]);

    // Parse FLAG_MARKERS
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_MARKERS),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    extract_arg(3, POS, LEN, int_cls, TEMP, storage, linker, code);
    field(int_cls, 0, TEMP, code);
    code.extend([W::LocalTee(COUNT), W::I32Const(0), W::I32LtS]);
    reject_iae("negative marker count", linker, code);
    code.extend([
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    extract_arg(3, POS, LEN, cls_cls, TEMP, storage, linker, code);
    code.extend([W::LocalGet(TEMP), W::Call(is_iface), W::I32Eqz]);
    reject_lce("Marker is not an interface", linker, code);
    // Deduplicate against existing IFACES[0..IFACE_COUNT]
    emit_append_unique_iface(IFACES, IFACE_COUNT, TEMP, J, DUP, class_array, code);
    code.extend([
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);

    // Parse FLAG_SERIALIZABLE
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_SERIALIZABLE),
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(linker.class_mirror(serializable).1),
        W::LocalSet(TEMP),
    ]);
    emit_append_unique_iface(IFACES, IFACE_COUNT, TEMP, J, DUP, class_array, code);
    code.push(W::End);

    // Parse FLAG_BRIDGES (validate count, types, and parameter counts)
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_BRIDGES),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    extract_arg(3, POS, LEN, int_cls, TEMP, storage, linker, code);
    field(int_cls, 0, TEMP, code);
    code.extend([W::LocalTee(COUNT), W::I32Const(0), W::I32LtS]);
    reject_iae("negative bridge count", linker, code);
    code.extend([
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    extract_arg(3, POS, LEN, mt_cls, TEMP, storage, linker, code);
    code.extend([
        W::LocalGet(TEMP),
        W::Call(pcount),
        W::LocalGet(SAM_TYPE),
        W::Call(pcount),
        W::I32Ne,
    ]);
    reject_lce("Bridge method arity mismatch", linker, code);
    code.extend([
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);

    // Validate SAM and instantiated method types and implementation handle compatibility:
    // 1. samType.parameterCount() == dynType.parameterCount()
    code.extend([
        W::LocalGet(SAM_TYPE),
        W::Call(pcount),
        W::LocalGet(DYN_TYPE),
        W::Call(pcount),
        W::I32Ne,
    ]);
    reject_lce("Incorrect number of parameters for instantiated method", linker, code);

    // 2. If non-varargs, factoryType.parameterCount() + dynType.parameterCount() == impl.type().parameterCount()
    code.extend([
        W::LocalGet(IMPL),
        W::Call(mh_varargs),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(pcount),
        W::LocalGet(DYN_TYPE),
        W::Call(pcount),
        W::I32Add,
        W::LocalGet(IMPL),
        W::Call(mh_type),
        W::Call(pcount),
        W::I32Ne,
    ]);
    reject_lce("Incorrect number of parameters for implementation method", linker, code);
    code.push(W::End);

    // 3. Reject void-returning implementation when dynType returns non-void
    code.extend([
        W::LocalGet(DYN_TYPE),
        W::Call(rtype),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalGet(IMPL),
        W::Call(mh_type),
        W::Call(rtype),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32And,
    ]);
    reject_lce("Type mismatch for lambda return: void is not convertible", linker, code);

    // Adapt impl to fullType = dynType.insertParameterTypes(0, factoryType.parameterArray()).
    // Wrap WrongMethodTypeException in LambdaConversionException.
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(IMPL),
        W::LocalGet(DYN_TYPE),
        W::I32Const(0),
        W::LocalGet(2),
        W::Call(parray),
        W::Call(insert_params),
        W::Call(mh_as_type),
        W::LocalSet(ADAPTED_IMPL),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefTestNonNull(HeapType::Concrete(wmte)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::LambdaConversionException),
        W::LocalGet(TEMP),
        W::Call(concat::word("Type mismatch for lambda implementation", linker)),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);

    // Copy IFACES[0..IFACE_COUNT] into exact-sized FINAL_IFACES.
    code.extend([
        W::LocalGet(IFACE_COUNT),
        W::ArrayNewDefault(class_array),
        W::LocalTee(FINAL_IFACES),
        cast(class_array),
        W::I32Const(0),
        W::LocalGet(IFACES),
        cast(class_array),
        W::I32Const(0),
        W::LocalGet(IFACE_COUNT),
        W::ArrayCopy {
            array_type_index_dst: class_array,
            array_type_index_src: class_array,
        },
        // Choose classloader: caller.lookupClass().getClassLoader(), falling back to targetInterface.getClassLoader()
        W::LocalGet(0),
        W::Call(virtual_call(lookup::BUILTIN, "lookupClass", CLASS, linker)?),
        W::Call(get_loader),
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET_IFACE),
        W::Call(get_loader),
        W::LocalSet(LOADER),
        W::End,
    ]);

    // Non-capturing lambda (factoryType.parameterCount() == 0): create singleton proxy eagerly.
    code.extend([
        W::LocalGet(2),
        W::Call(pcount),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET_IFACE),
        W::LocalGet(LOADER),
        W::LocalGet(FINAL_IFACES),
        W::LocalGet(1),
        W::LocalGet(ADAPTED_IMPL),
        W::StructNew(handler_cls),
        W::Call(new_proxy),
        W::Call(constant_mh),
        W::I32Const(1),
        W::StructNew(ccs_cls),
        W::Return,
        W::End,
    ]);

    // Capturing lambda: wrap LAMBDA_FACTORY MethodHandle in ConstantCallSite.
    code.extend([
        W::LocalGet(2),
        W::LocalGet(LOADER),
        W::LocalGet(FINAL_IFACES),
        W::LocalGet(1),
        W::LocalGet(ADAPTED_IMPL),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 4,
        },
        W::I32Const(method_handle::LAMBDA_FACTORY),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(mh_inst),
        W::I32Const(1),
        W::StructNew(ccs_cls),
    ]);

    Ok(vec![
        ValType::I32, // 4 LEN
        ValType::I32, // 5 POS
        PAYLOAD,      // 6 SAM_TYPE
        PAYLOAD,      // 7 IMPL
        PAYLOAD,      // 8 DYN_TYPE
        ValType::I32, // 9 FLAGS
        PAYLOAD,      // 10 TEMP
        PAYLOAD,      // 11 TARGET_IFACE
        PAYLOAD,      // 12 IFACES
        ValType::I32, // 13 IFACE_COUNT
        ValType::I32, // 14 COUNT
        ValType::I32, // 15 IDX
        ValType::I32, // 16 J
        ValType::I32, // 17 DUP
        PAYLOAD,      // 18 LOADER
        PAYLOAD,      // 19 ADAPTED_IMPL
        PAYLOAD,      // 20 FINAL_IFACES
    ])
}

fn emit_append_unique_iface(
    ifaces: u32,
    count: u32,
    candidate: u32,
    j: u32,
    dup: u32,
    class_array: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(dup),
        W::I32Const(0),
        W::LocalSet(j),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(j),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ifaces),
        cast(class_array),
        W::LocalGet(j),
        W::ArrayGet(class_array),
        W::LocalGet(candidate),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(dup),
        W::Br(2),
        W::End,
        W::LocalGet(j),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(j),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(dup),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ifaces),
        cast(class_array),
        W::LocalGet(count),
        W::LocalGet(candidate),
        W::ArraySet(class_array),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(count),
        W::End,
    ]);
}

/// Dispatch capturing LAMBDA_FACTORY MethodHandles inside `method_handle::dispatch`.
pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    locals: &mut Vec<ValType>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let meta = 3 + locals.len() as u32;
    let bound = meta + 1;
    locals.extend([PAYLOAD, PAYLOAD]);

    let handler_cls = linker.builtin_instance(HANDLER);
    let insert_args = static_call(
        class,
        Builtin::Language(Class::MethodHandles),
        "insertArguments",
        "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let new_proxy = static_call(
        class,
        Builtin::Proxy,
        "newProxyInstance",
        "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
        linker,
    )?;

    field(class, 2, 0, code); // KIND
    code.extend([
        W::I32Const(method_handle::LAMBDA_FACTORY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, 1, 0, code); // TARGET = Object[4] { loader, interfaces, samName, adaptedImpl }
    code.extend([
        W::LocalTee(meta),
        cast(array),
        W::I32Const(3),
        W::ArrayGet(array),
        W::I32Const(0),
        W::LocalGet(1),
        W::Call(insert_args),
        W::LocalSet(bound),
        W::LocalGet(meta),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalGet(meta),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::LocalGet(meta),
        cast(array),
        W::I32Const(2),
        W::ArrayGet(array),
        W::LocalGet(bound),
        W::StructNew(handler_cls),
        W::Call(new_proxy),
        W::Return,
        W::End,
    ]);
    Ok(())
}

fn emit_handler_invoke<R: Read + Seek>(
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

    mh_proxies::emit_object_method_dispatch(class, 1, 2, 3, NAME, linker, code)?;
    mh_proxies::emit_default_method_dispatch(class, 1, 2, 3, linker, code)?;

    // Dispatch SAM and bridge methods matching samName
    code.extend([W::LocalGet(2), W::Call(m_name)]);
    field(class, SAM_NAME, 0, code);
    code.extend([
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    field(class, BOUND_TARGET, 0, code);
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

//! Runtime java.lang.invoke.LambdaMetafactory (metafactory & altMetafactory),
//! backed by dynamic Proxy + javawc/internal/LambdaProxyHandler.
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PRIVATE, STATIC, VARARGS};
use crate::wasm::bytecode::{
    Body, Signature, Value, arrays,
    boxing::Primitive,
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    reflection::Type,
    resource::serialization,
};

use super::{Class, lookup, method_handle, method_type, mh_proxies};

pub(super) const OWNER: Builtin = Builtin::Language(Class::LambdaMetafactory);
pub(in crate::wasm::bytecode) const HANDLER: Builtin = Builtin::Language(Class::LambdaProxyHandler);

// LambdaProxyHandler fields: 0 = samName (String), 1 = boundTarget (MethodHandle)
const SAM_NAME: u32 = 0;
const BOUND_TARGET: u32 = 1;
// Slots 2..4 are the bridge descriptors, serialized form and lookup class.
pub(in crate::wasm::bytecode) const SERIALIZED: u32 = 3;
pub(in crate::wasm::bytecode) const HANDLER_FIELDS: &[ValType] = &[PAYLOAD; 5];
const WIRE: Builtin = Builtin::Serialization(serialization::Class::Lambda);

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

fn reject_lce<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::LambdaConversionException),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn reject_iae<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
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
        W::Call(static_call(
            class,
            OWNER,
            "altMetafactory",
            ALT_DESC,
            linker,
        )?),
    ]);
    Ok(vec![])
}

fn check_group_count<R: Read + Seek>(
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(count));
    if linker.classes.target_release() < 17 {
        // Older metafactories created an array before copying the group.
        arrays::check_length(count, linker.throw_negative_array_size(), code);
    } else {
        code.extend([W::LocalGet(count), W::I32Const(0), W::I32LtS]);
        reject_iae("negative argument count", linker, code);
    }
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

/// Strict linkage permits boxing followed by a reference widening, or
/// unboxing followed by a primitive widening. MethodHandle.asType also
/// accepts downcasts, which would defer invalid lambda signatures to invocation.
fn strict_conversion<R: Read + Seek>(
    from: u32,
    to: u32,
    assignable: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let primitive = virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::LocalGet(from),
        W::LocalGet(to),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(1),
        W::End,
        W::LocalGet(to),
        W::Call(primitive),
        W::If(BlockType::Empty),
    ]);
    for source in Primitive::VALUES {
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(source));
        code.extend([
            W::LocalGet(from),
            W::Call(linker.primitive_mirror(source).1),
            W::RefEq,
            W::LocalGet(from),
            W::Call(linker.class_mirror(wrapper).1),
            W::RefEq,
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(0),
        ]);
        for target in Primitive::VALUES {
            if source.widens_to(target) {
                code.extend([
                    W::LocalGet(to),
                    W::Call(linker.primitive_mirror(target).1),
                    W::RefEq,
                    W::I32Or,
                ]);
            }
        }
        code.extend([W::Br(2), W::End]);
    }
    code.extend([W::I32Const(0), W::Br(1), W::End]);
    // void can only be converted to itself, handled by the equality test.
    code.extend([
        W::LocalGet(from),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Br(1),
        W::End,
        W::LocalGet(to),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for source in Primitive::VALUES {
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(source));
        code.extend([
            W::LocalGet(from),
            W::Call(linker.primitive_mirror(source).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Call(linker.class_mirror(wrapper).1),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(from), W::End, W::Call(assignable), W::End]);
    Ok(())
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
    const BRIDGE: u32 = 21;
    const REF_KIND: u32 = 22;
    const CAPTURES: u32 = 23;
    const IMPL_TYPE: u32 = 24;
    const FROM: u32 = 25;
    const TO: u32 = 26;
    const BRIDGES: u32 = 27;
    const INFO: u32 = 28;
    const TEMPLATE: u32 = 29;

    linker.handle_features.lambda_factory = true;

    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    let mt_cls = linker.classes.load_builtin(method_type::BUILTIN);
    let mh_cls = linker.classes.load_builtin(method_handle::HANDLE);
    let int_cls = linker
        .classes
        .load_builtin(Builtin::Wrapper(Primitive::Int));
    let cls_cls = linker.classes.load_builtin(Builtin::Class);
    let serializable = linker.classes.load_builtin(Builtin::Serializable);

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

    code.push(W::LocalGet(0));
    if linker.classes.target_release() >= 15 {
        code.push(W::Call(virtual_call(
            lookup::BUILTIN,
            "hasFullPrivilegeAccess",
            "()Z",
            linker,
        )?));
    } else {
        code.extend([
            W::Call(virtual_call(lookup::BUILTIN, "lookupModes", "()I", linker)?),
            W::I32Const(i32::from(PRIVATE)),
            W::I32And,
        ]);
    }
    code.push(W::I32Eqz);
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

    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    // Parse FLAG_MARKERS
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_MARKERS),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    extract_arg(3, POS, LEN, int_cls, TEMP, storage, linker, code);
    field(int_cls, 0, TEMP, code);
    check_group_count(COUNT, linker, code);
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
    emit_append_unique_iface(
        IFACES,
        IFACE_COUNT,
        TEMP,
        J,
        DUP,
        class_array,
        W::RefEq,
        code,
    );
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
    // A marker or the functional interface may already extend Serializable.
    emit_append_unique_iface(
        IFACES,
        IFACE_COUNT,
        TEMP,
        J,
        DUP,
        class_array,
        W::Call(assignable),
        code,
    );
    code.push(W::End);

    // Keep the bridge slice for descriptor validation after parsing.
    code.extend([W::LocalGet(LEN), W::LocalSet(BRIDGE)]);
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_BRIDGES),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    extract_arg(3, POS, LEN, int_cls, TEMP, storage, linker, code);
    field(int_cls, 0, TEMP, code);
    check_group_count(COUNT, linker, code);
    code.extend([
        W::LocalGet(COUNT),
        W::LocalGet(LEN),
        W::LocalGet(POS),
        W::I32Sub,
        W::I32GtU,
    ]);
    reject_iae("missing argument", linker, code);
    code.extend([
        W::LocalGet(COUNT),
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(objects),
        W::LocalSet(BRIDGES),
        W::End,
        W::LocalGet(POS),
        W::LocalSet(BRIDGE),
    ]);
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
        W::LocalGet(BRIDGES),
        cast(objects),
        W::LocalGet(IDX),
        W::LocalGet(TEMP),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "toMethodDescriptorString",
            TEXT,
            linker,
        )?),
        W::ArraySet(objects),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);

    if linker.classes.target_release() >= 17 {
        code.extend([W::LocalGet(POS), W::LocalGet(LEN), W::I32Ne]);
        reject_iae("too many arguments", linker, code);
    }

    let index_of = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
    ]);
    for ch in b".;[/<>" {
        code.extend([
            W::LocalGet(1),
            W::I32Const(i32::from(*ch)),
            W::Call(index_of),
            W::I32Const(0),
            W::I32GeS,
            W::I32Or,
        ]);
    }
    reject_lce("Illegal lambda method name", linker, code);

    // revealDirect enforces the caller's access rights in addition to
    // excluding combinators. Only invocation and constructor kinds are legal.
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(IMPL),
        W::Call(virtual_call(
            lookup::BUILTIN,
            "revealDirect",
            "(Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandleInfo;",
            linker,
        )?),
        W::LocalTee(INFO),
        W::Call(virtual_call(
            Builtin::Language(Class::MethodHandleInfo),
            "getReferenceKind",
            "()I",
            linker,
        )?),
        W::LocalSet(REF_KIND),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::IllegalArgumentException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::LambdaConversionException),
        W::Call(concat::word(
            "Implementation is not direct or accessible",
            linker,
        )),
        code,
    );
    code.extend([W::End, W::LocalGet(REF_KIND), W::I32Const(5), W::I32LtS]);
    reject_lce("Unsupported implementation kind", linker, code);

    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    code.extend([
        W::LocalGet(2),
        W::Call(pcount),
        W::LocalSet(CAPTURES),
        W::LocalGet(IMPL),
        W::Call(mh_type),
        W::LocalTee(IMPL_TYPE),
        W::Call(pcount),
        W::LocalGet(CAPTURES),
        W::LocalGet(DYN_TYPE),
        W::Call(pcount),
        W::I32Add,
        W::I32Ne,
    ]);
    reject_lce(
        "Incorrect number of parameters for implementation method",
        linker,
        code,
    );

    // Check each implementation parameter, including a bound or unbound receiver.
    code.extend([
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(IMPL_TYPE),
        W::Call(pcount),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(IMPL_TYPE),
        W::LocalGet(IDX),
        W::Call(parameter),
        W::LocalSet(TO),
        W::LocalGet(IDX),
        W::LocalGet(CAPTURES),
        W::I32LtU,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(2),
        W::LocalGet(IDX),
        W::Call(parameter),
        W::Else,
        W::LocalGet(DYN_TYPE),
        W::LocalGet(IDX),
        W::LocalGet(CAPTURES),
        W::I32Sub,
        W::Call(parameter),
        W::End,
        W::LocalSet(FROM),
        // JVM reference kinds 5, 7 and 9 have receivers. Kinds 6 and 8 do not.
        W::LocalGet(IDX),
        W::I32Eqz,
        W::LocalGet(REF_KIND),
        W::I32And,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(TO),
        W::LocalGet(FROM),
        W::Call(assignable),
        W::Else,
        W::LocalGet(IDX),
        W::LocalGet(CAPTURES),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(FROM),
        W::LocalGet(TO),
        W::RefEq,
        W::Else,
    ]);
    strict_conversion(FROM, TO, assignable, linker, code)?;
    code.extend([W::End, W::End, W::I32Eqz]);
    reject_lce("Type mismatch for lambda argument", linker, code);
    code.extend([
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
    ]);

    // Validate the primary descriptor followed by every requested bridge.
    code.extend([
        W::LocalGet(SAM_TYPE),
        W::LocalSet(TEMP),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(pcount),
        W::LocalGet(DYN_TYPE),
        W::Call(pcount),
        W::I32Ne,
    ]);
    reject_lce(
        "Incorrect number of parameters for instantiated method",
        linker,
        code,
    );
    code.extend([
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(DYN_TYPE),
        W::Call(pcount),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TEMP),
        W::LocalGet(IDX),
        W::Call(parameter),
        W::LocalGet(DYN_TYPE),
        W::LocalGet(IDX),
        W::Call(parameter),
        W::Call(assignable),
        W::I32Eqz,
    ]);
    reject_lce("Type mismatch for dynamic parameter", linker, code);
    code.extend([
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(DYN_TYPE),
        W::Call(rtype),
        W::LocalSet(FROM),
        W::LocalGet(TEMP),
        W::Call(rtype),
        W::LocalSet(TO),
    ]);
    strict_conversion(FROM, TO, assignable, linker, code)?;
    code.push(W::I32Eqz);
    reject_lce("Type mismatch for dynamic return", linker, code);
    code.extend([
        W::LocalGet(BRIDGE),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(storage),
        W::LocalGet(BRIDGE),
        W::ArrayGet(storage),
        W::LocalSet(TEMP),
        W::LocalGet(BRIDGE),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(BRIDGE),
        W::Br(0),
        W::End,
        W::End,
    ]);

    // Reject void-returning implementation when dynType returns non-void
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
    reject_lce(
        "Type mismatch for lambda return: void is not convertible",
        linker,
        code,
    );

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
        W::Call(concat::word(
            "Type mismatch for lambda implementation",
            linker,
        )),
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

    // Preserve the direct member before adaptation or binding erases its
    // identity. The immutable factory metadata is shared across captures.
    let info = Builtin::Language(Class::MethodHandleInfo);
    let descriptor = virtual_call(
        method_type::BUILTIN,
        "toMethodDescriptorString",
        TEXT,
        linker,
    )?;
    let name = virtual_call(Builtin::Class, "getName", TEXT, linker)?;
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    let intern = virtual_call(Builtin::String, "intern", TEXT, linker)?;
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(FLAG_SERIALIZABLE),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(REF_KIND),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::LocalGet(0),
        W::Call(virtual_call(lookup::BUILTIN, "lookupClass", CLASS, linker)?),
        W::LocalGet(TARGET_IFACE),
        W::Call(name),
        W::I32Const(46),
        W::I32Const(47),
        W::Call(replace),
        W::Call(intern),
        W::LocalGet(1),
        W::Call(intern),
        W::LocalGet(SAM_TYPE),
        W::Call(descriptor),
        W::Call(intern),
        W::LocalGet(INFO),
        W::Call(virtual_call(info, "getDeclaringClass", CLASS, linker)?),
        W::Call(name),
        W::I32Const(46),
        W::I32Const(47),
        W::Call(replace),
        W::Call(intern),
        W::LocalGet(INFO),
        W::Call(virtual_call(info, "getName", TEXT, linker)?),
        W::Call(intern),
        W::LocalGet(INFO),
        W::Call(virtual_call(
            info,
            "getMethodType",
            "()Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(descriptor),
        W::Call(intern),
        W::LocalGet(DYN_TYPE),
        W::Call(descriptor),
        W::Call(intern),
        W::StructNew(linker.builtin_instance(WIRE)),
        W::LocalSet(TEMPLATE),
        W::End,
    ]);

    // Non-capturing lambda (factoryType.parameterCount() == 0): create singleton proxy eagerly.
    code.extend([
        W::LocalGet(2),
        W::Call(pcount),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TARGET_IFACE),
        W::LocalGet(1),
        W::LocalGet(ADAPTED_IMPL),
        W::LocalGet(BRIDGES),
        W::LocalGet(TEMPLATE),
        W::LocalGet(0),
        W::Call(virtual_call(lookup::BUILTIN, "lookupClass", CLASS, linker)?),
    ]);
    mh_proxies::register_handler(HANDLER, TEMP, linker, code);
    code.extend([
        W::LocalGet(LOADER),
        W::LocalGet(FINAL_IFACES),
        cast(class_array),
        W::LocalGet(TEMP),
    ]);
    linker.runtime_proxy_factory().create_lambda(code);
    code.extend([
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
        W::LocalGet(BRIDGES),
        W::LocalGet(TEMPLATE),
        W::LocalGet(0),
        W::Call(virtual_call(lookup::BUILTIN, "lookupClass", CLASS, linker)?),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 7,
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
        ValType::I32, // 21 BRIDGE
        ValType::I32, // 22 REF_KIND
        ValType::I32, // 23 CAPTURES
        PAYLOAD,      // 24 IMPL_TYPE
        PAYLOAD,      // 25 FROM
        PAYLOAD,      // 26 TO
        PAYLOAD,      // 27 BRIDGES
        PAYLOAD,      // 28 INFO
        PAYLOAD,      // 29 TEMPLATE
    ])
}

fn emit_append_unique_iface(
    ifaces: u32,
    count: u32,
    candidate: u32,
    j: u32,
    dup: u32,
    class_array: u32,
    matches: W<'static>,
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
        W::LocalGet(candidate),
        W::LocalGet(ifaces),
        cast(class_array),
        W::LocalGet(j),
        W::ArrayGet(class_array),
        matches,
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
    let template = bound + 1;
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD]);

    let insert_args = static_call(
        class,
        Builtin::Language(Class::MethodHandles),
        "insertArguments",
        "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;

    field(class, 2, 0, code); // KIND
    code.extend([
        W::I32Const(method_handle::LAMBDA_FACTORY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, 1, 0, code); // TARGET = Object[7] { loader, interfaces, samName, adaptedImpl, bridges, template, owner }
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
        W::I32Const(2),
        W::ArrayGet(array),
        W::LocalGet(bound),
        W::LocalGet(meta),
        cast(array),
        W::I32Const(4),
        W::ArrayGet(array),
        W::LocalGet(meta),
        cast(array),
        W::I32Const(5),
        W::ArrayGet(array),
        W::LocalTee(template),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    // Capture the boxed invocation arguments independently of the caller's array.
    let wire = linker.builtin_instance(WIRE);
    field(wire, 0, template, code);
    code.extend([
        W::LocalGet(1),
        W::Call(linker.array_helper(arrays::Helper::Clone)),
    ]);
    for slot in 2..10 {
        field(wire, slot, template, code);
    }
    code.extend([
        W::StructNew(wire),
        W::End,
        W::LocalGet(meta),
        cast(array),
        W::I32Const(6),
        W::ArrayGet(array),
    ]);
    mh_proxies::register_handler(HANDLER, bound, linker, code);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    for index in [0, 1] {
        code.extend([
            W::LocalGet(meta),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
    }
    code.extend([cast(classes), W::LocalGet(bound)]);
    linker.runtime_proxy_factory().create_lambda(code);
    code.extend([W::Return, W::End]);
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
    code.extend([W::Call(linker.string_equals()), W::If(BlockType::Empty)]);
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

/// The private hook returns a new replacement on every call. The captured
/// objects retain their identity while the argument array belongs to the copy.
pub(in crate::wasm::bytecode) fn write_replace<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let proxy = linker.classes.load_builtin(Builtin::Proxy);
    let handler = linker.classes.load_builtin(HANDLER);
    let wire = linker.builtin_instance(WIRE);
    let mut code = Vec::new();
    field(proxy, 0, 0, &mut code);
    code.push(W::LocalSet(1));
    field(handler, SERIALIZED, 1, &mut code);
    code.push(W::LocalSet(1));
    for slot in 0..10 {
        field(wire, slot, 1, &mut code);
        if slot == 1 {
            code.push(W::Call(linker.array_helper(arrays::Helper::Clone)));
        }
    }
    code.extend([W::StructNew(wire), W::End]);
    (
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(crate::wasm::bytecode::classes::OBJECT)),
        },
        Body::new([PAYLOAD], code),
    )
}

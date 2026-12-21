//! Adapt the trailing arguments before entering the fixed-arity dispatcher.

use super::*;
use crate::wasm::bytecode::exceptions;

const ARGS: u32 = 1;
const SITE: u32 = 2;
const METHOD_TYPE: u32 = 3;
const COUNT: u32 = 4;
const FIXED: u32 = 5;
const ARRAY_TYPE: u32 = 6;
const TAIL: u32 = 7;
const INDEX: u32 = 8;
const PACKED: u32 = 9;
const ELEMENT: u32 = 10;
const COMPONENT: u32 = 11;
const SOURCE: u32 = 12;
const DEST: u32 = 13;

// A reference cast can fail at execution time. Illegal primitive conversions
// instead fail at adaptation time, even when a supplied value is null.
fn check_conversion<R: Read + Seek>(
    assignable: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let primitive = virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(SOURCE),
        W::LocalGet(DEST),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(SOURCE),
        W::Call(primitive),
        W::LocalGet(DEST),
        W::Call(primitive),
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    for p in Primitive::VALUES {
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(p));
        let boxed = Type::Reference(wrapper).mirror(linker);
        let raw = Type::Primitive(p).mirror(linker);
        code.extend([
            W::LocalGet(SOURCE),
            W::Call(raw),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(DEST),
            W::Call(boxed),
            W::Call(assignable),
            W::BrIf(1),
            W::End,
            W::LocalGet(DEST),
            W::Call(raw),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(SOURCE),
            W::Call(boxed),
            W::Call(assignable),
            W::BrIf(1),
        ]);
        for from in Primitive::VALUES
            .into_iter()
            .filter(|&from| from != p && from.widens_to(p))
        {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(from));
            code.extend([
                W::LocalGet(SOURCE),
                W::Call(Type::Primitive(from).mirror(linker)),
                W::RefEq,
                W::BrIf(1),
                W::LocalGet(SOURCE),
                W::Call(Type::Reference(wrapper).mirror(linker)),
                W::RefEq,
                W::BrIf(1),
            ]);
        }
        code.push(W::End);
    }
    throw(WRONG, linker, code);
    code.push(W::End);
    Ok(())
}

// Both asType and invoke check all argument and return types before touching
// values. A non-null result identifies a tail that must be collected.
pub(in crate::wasm::bytecode) fn check<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.classes.load_builtin(HANDLE);
    let signature = Signature {
        params: vec![
            Value::Ref(class),
            Value::Int,
            Value::Ref(linker.classes.load_builtin(method_type::BUILTIN)),
        ],
        result: Some(Value::Ref(linker.classes.load_builtin(Builtin::Class))),
    };
    let mut instructions = Vec::new();
    let code = &mut instructions;
    let returns = virtual_call(
        method_type::BUILTIN,
        "returnType",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(METHOD_TYPE),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalSet(FIXED),
        W::LocalGet(1),
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
    ]);
    field(class, VARARGS_FLAG, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::LocalGet(FIXED),
        W::I32Eq,
        W::BrIf(1),
    ]);
    throw(WRONG, linker, code);
    code.extend([
        W::End,
        W::LocalGet(COUNT),
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(FIXED),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    throw(WRONG, linker, code);
    code.extend([
        W::End,
        W::LocalGet(METHOD_TYPE),
        W::LocalGet(FIXED),
        W::Call(parameter),
        W::LocalSet(ARRAY_TYPE),
        // Only the call site's declared array type enables pass-through.
        W::LocalGet(SITE),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(COUNT),
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Add,
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(ARRAY_TYPE),
        W::LocalGet(SITE),
        W::LocalGet(FIXED),
        W::Call(parameter),
        W::Call(assignable),
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::LocalSet(FIXED),
        W::Br(2),
        W::End,
        W::End,
        W::LocalGet(ARRAY_TYPE),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(COMPONENT),
        W::End,
        // Resolve the complete call-site adaptation before converting any value.
        // Erased arguments and exact type matches always pass this phase.
        W::Block(BlockType::Empty),
        W::LocalGet(SITE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(SITE),
        W::LocalGet(METHOD_TYPE),
        W::RefEq,
        W::BrIf(0),
        // Return values flow from the target to the call site, in the
        // opposite direction to parameters. Either end may discard void.
        W::LocalGet(METHOD_TYPE),
        W::Call(returns),
        W::LocalSet(SOURCE),
        W::LocalGet(SITE),
        W::Call(returns),
        W::LocalSet(DEST),
        W::Loop(BlockType::Empty),
        W::LocalGet(SOURCE),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::LocalGet(DEST),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    check_conversion(assignable, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SITE),
        W::LocalGet(INDEX),
        W::Call(parameter),
        W::LocalSet(SOURCE),
        W::LocalGet(INDEX),
        W::LocalGet(FIXED),
        W::I32LtU,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(METHOD_TYPE),
        W::LocalGet(INDEX),
        W::Call(parameter),
        W::Else,
        W::LocalGet(COMPONENT),
        W::End,
        W::LocalSet(DEST),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COMPONENT),
        W::End,
    ]);
    Ok((signature, Body::new(locals(), instructions)))
}

fn locals() -> Vec<ValType> {
    vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ]
}

pub(super) fn prepare<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parameter = virtual_call(
        method_type::BUILTIN,
        "parameterType",
        "(I)Ljava/lang/Class;",
        linker,
    )?;
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(METHOD_TYPE),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalSet(FIXED),
        W::LocalGet(ARGS),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(ARGS),
        cast(array),
        W::ArrayLen,
        W::End,
        W::LocalSet(COUNT),
        W::LocalGet(0),
        W::LocalGet(COUNT),
        W::LocalGet(SITE),
        W::Call(linker.handle_conversion()),
        W::LocalTee(COMPONENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(FIXED),
        W::End,
        // Reflection uses IllegalArgumentException for failed argument
        // conversions. Validate fixed arguments here with method-handle
        // exceptions, without changing a caller-owned Object[].
        W::Block(BlockType::Empty),
        W::LocalGet(SITE),
        W::LocalGet(METHOD_TYPE),
        W::RefEq,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(FIXED),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(METHOD_TYPE),
        W::LocalGet(INDEX),
        W::Call(parameter),
        W::LocalSet(DEST),
        W::LocalGet(ARGS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ELEMENT),
    ]);
    value(DEST, Some(ELEMENT), linker, code)?;
    // A widened primitive may next be boxed into a reference parameter of
    // another adapter. Preserve the converted wrapper, copying on first change.
    code.extend([
        W::LocalTee(SOURCE),
        W::LocalGet(ELEMENT),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PACKED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalTee(PACKED),
        cast(array),
        W::I32Const(0),
        W::LocalGet(ARGS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(PACKED),
        W::LocalSet(ARGS),
        W::End,
        W::LocalGet(ARGS),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(SOURCE),
        W::ArraySet(array),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::Block(BlockType::Empty),
        W::LocalGet(COMPONENT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(COMPONENT),
        W::LocalGet(COUNT),
        W::LocalGet(FIXED),
        W::I32Sub,
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(TAIL),
        W::LocalGet(FIXED),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARGS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ELEMENT),
    ]);
    // Array.set implements Java unboxing and primitive widening. Only adapt
    // conversion errors here, leaving target exceptions untouched.
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(TAIL),
        W::LocalGet(INDEX),
        W::LocalGet(FIXED),
        W::I32Sub,
        W::LocalGet(ELEMENT),
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            linker,
        )?),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(PACKED),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            linker.exception(Builtin::IllegalArgumentException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PACKED),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    nonnull(ELEMENT, linker, code);
    throw(Builtin::ClassCastException, linker, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(PACKED),
        W::LocalGet(FIXED),
        W::If(BlockType::Empty),
        W::LocalGet(PACKED),
        cast(array),
        W::I32Const(0),
        W::LocalGet(ARGS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(FIXED),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
        W::LocalGet(PACKED),
        cast(array),
        W::LocalGet(FIXED),
        W::LocalGet(TAIL),
        W::ArraySet(array),
        W::LocalGet(PACKED),
        W::LocalSet(ARGS),
        W::End,
        // Restore the dispatcher's type and empty receiver slots.
        W::LocalGet(METHOD_TYPE),
        W::LocalSet(2),
        W::RefNull(NULL_REF),
        W::LocalSet(3),
    ]);
    Ok(locals())
}

// A collector keeps its fixed handle in TARGET. Repeated asFixedArity calls
// return that exact object, including when the array type was narrowed.
pub(super) fn fixed(class: u32, code: &mut Vec<W<'static>>) {
    field(class, VARARGS_FLAG, 0, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    field(class, TARGET, 0, code);
    code.extend([W::Else, W::LocalGet(0), W::End]);
}

pub(super) fn wrap(handle: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(handle, TYPE, local, code);
    code.push(W::LocalGet(local));
    field(handle, KIND, local, code);
    code.extend([W::I32Const(1), W::RefNull(NULL_REF), W::StructNew(handle)]);
}

pub(super) fn finish_member<R: Read + Seek>(
    flags: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let handle = linker.builtin_instance(HANDLE);
    code.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(handle),
        W::LocalSet(temp),
        W::LocalGet(flags),
        W::I32Const(i32::from(VARARGS)),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    wrap(handle, temp, code);
    code.extend([W::Else, W::LocalGet(temp), W::End]);
}

pub(super) fn with_varargs<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
    ]);
    field(class, TYPE, 0, code);
    code.extend([
        W::Call(virtual_call(
            method_type::BUILTIN,
            "lastParameterType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            HANDLE,
            "asVarargsCollector",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::Else,
    ]);
    fixed(class, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn collector<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SIGNATURE: u32 = 2;
    const LAST: u32 = 3;
    const FORMAL: u32 = 4;
    const BASE: u32 = 5;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    field(class, TYPE, 0, code);
    code.extend([
        W::LocalTee(SIGNATURE),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(LAST),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(SIGNATURE),
        W::LocalGet(LAST),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(FORMAL),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    fixed(class, code);
    code.extend([
        W::LocalSet(BASE),
        W::LocalGet(FORMAL),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    field(class, VARARGS_FLAG, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::Else,
        W::LocalGet(BASE),
        W::LocalGet(SIGNATURE),
        W::LocalGet(LAST),
        W::LocalGet(1),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeParameterType",
            "(ILjava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(virtual_call(HANDLE, "asType", adapt::AS_TYPE, linker)?),
        W::LocalSet(BASE),
        W::End,
    ]);
    wrap(class, BASE, code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

// A variable-arity wrapper can disclose its underlying member through
// reference-only views. A standalone asType adapter is still indirect.
// Stop at any cast, primitive conversion or argument collection boundary.
pub(super) fn member_target<R: Read + Seek>(
    slot: u32,
    target: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    let class = linker.classes.load_builtin(HANDLE);
    let mt = method_type::BUILTIN;
    let count = virtual_call(mt, "parameterCount", "()I", linker)?;
    let param = virtual_call(mt, "parameterType", "(I)Ljava/lang/Class;", linker)?;
    let returns = virtual_call(mt, "returnType", "()Ljava/lang/Class;", linker)?;
    let accepts = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    field(class, VARARGS_FLAG, slot, code);
    code.push(If(BlockType::Empty));
    field(class, TARGET, slot, code);
    code.extend([
        LocalSet(slot),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
    ]);
    field(class, KIND, slot, code);
    code.extend([I32Const(adapt::KIND_ID), I32Ne, BrIf(1)]);
    field(class, TARGET, slot, code);
    code.push(LocalSet(target));
    field(class, VARARGS_FLAG, target, code);
    code.push(BrIf(1));
    field(class, TYPE, slot, code);
    code.push(Call(returns));
    field(class, TYPE, target, code);
    code.extend([Call(returns), Call(accepts), I32Eqz, BrIf(1)]);
    field(class, TYPE, slot, code);
    code.extend([Call(count), LocalTee(index)]);
    field(class, TYPE, target, code);
    code.extend([
        Call(count),
        I32Ne,
        BrIf(1),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(index),
        I32Eqz,
        BrIf(1),
        LocalGet(index),
        I32Const(1),
        I32Sub,
        LocalSet(index),
    ]);
    for handle in [target, slot] {
        field(class, TYPE, handle, code);
        code.extend([LocalGet(index), Call(param)]);
    }
    code.extend([
        Call(accepts),
        I32Eqz,
        BrIf(3),
        Br(0),
        End,
        End,
        LocalGet(target),
        LocalSet(slot),
        Br(0),
        End,
        End,
        End,
    ]);
    Ok(())
}

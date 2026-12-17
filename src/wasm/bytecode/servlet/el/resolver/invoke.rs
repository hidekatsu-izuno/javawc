//! Method and constructor calls share overload selection and EL coercion.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

// invoke(context, base, method, parameterTypes, arguments). Keep the
// application arrays untouched when coercing arguments for reflection.
const OWNER: u32 = 6;
const MEMBER: u32 = 7;
const FORMALS: u32 = 8;
const PARAMETERS: u32 = 9;
const CTOR: u32 = 10;
const INDEX: u32 = 11;
const FIXED: u32 = 12;
const COMPONENT: u32 = 13;
const TAIL: u32 = 14;

pub(super) fn emit<R: Read + Seek>(
    static_call_only: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let args = l.classes.load("[Ljava/lang/Object;")?;
    let types = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            CONTEXT,
            "setPropertyResolved",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?),
    ]);
    if static_call_only {
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Servlet(ElClass),
                "getKlass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalSet(OWNER),
            W::LocalGet(3),
            W::Call(word("<init>", l)),
            W::Call(virtual_call(
                Builtin::String,
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::LocalSet(CTOR),
        ]);
    } else {
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalSet(OWNER),
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Object,
                "toString",
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(3),
        ]);
    }
    c.extend([
        W::LocalGet(5),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: args,
            array_size: 0,
        },
        W::LocalSet(5),
        W::End,
        W::Block(BlockType::Empty),
        W::LocalGet(4),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    exceptions::open_catch(c);
    if static_call_only {
        c.extend([
            W::LocalGet(CTOR),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(OWNER),
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Class,
                "getConstructor",
                "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                l,
            )?),
            W::Else,
        ]);
    }
    c.extend([
        W::LocalGet(OWNER),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Class,
            "getMethod",
            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            l,
        )?),
    ]);
    if static_call_only {
        c.extend([
            W::LocalTee(MEMBER),
            W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
            W::I32Const(crate::java::classfile::STATIC as i32),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        missing(l, c);
        c.extend([W::End, W::LocalGet(MEMBER), W::End]);
    }
    c.extend([W::LocalSet(MEMBER), W::Br(2)]);
    exceptions::close_catch(c);
    rethrow_unless(MEMBER, Builtin::NoSuchMethodException, l, c);
    c.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(MEMBER),
        W::End,
        W::LocalGet(MEMBER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        if static_call_only {W::LocalGet(CTOR)} else { W::LocalGet(1) },
        W::LocalGet(if static_call_only {OWNER} else {2}),
        W::LocalGet(3),
        W::LocalGet(5),
        W::Call(if static_call_only {
            static_call(class,Builtin::Servlet(ElIndex),"findStaticMember",
                "(ZLjava/lang/Class;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;",l)?
        } else {
            static_call(class,Builtin::Servlet(ElIndex),"findBeanMethod",
                "(Ljakarta/el/ELContext;Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/reflect/Method;",l)?
        }),
        W::LocalTee(MEMBER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    missing(l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(CTOR),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(MEMBER),
        W::Call(virtual_call(
            Builtin::ReflectConstructor,
            "getParameterTypes",
            "()[Ljava/lang/Class;",
            l,
        )?),
        W::Else,
        W::LocalGet(MEMBER),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterTypes",
            "()[Ljava/lang/Class;",
            l,
        )?),
        W::End,
        W::LocalTee(FORMALS),
        cast(types),
        W::ArrayLen,
        W::LocalTee(FIXED),
        W::ArrayNewDefault(args),
        W::LocalSet(PARAMETERS),
    ]);
    prepare_tail(class, types, args, l, c)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(FIXED),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PARAMETERS),
        cast(args),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::LocalGet(5),
        cast(args),
        W::LocalGet(INDEX),
        W::ArrayGet(args),
        W::LocalGet(FORMALS),
        cast(types),
        W::LocalGet(INDEX),
        W::ArrayGet(types),
        W::Call(virtual_call(
            CONTEXT,
            "convertToType",
            "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;",
            l,
        )?),
        W::ArraySet(args),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    pack_tail(class, args, l, c)?;
    exceptions::open_catch(c);
    if static_call_only {
        c.extend([
            W::LocalGet(CTOR),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(MEMBER),
            W::LocalGet(PARAMETERS),
            W::Call(virtual_call_from(
                class,
                Builtin::ReflectConstructor,
                "newInstance",
                "([Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::Else,
            W::LocalGet(MEMBER),
            W::RefNull(NULL_REF),
            W::LocalGet(PARAMETERS),
            W::Call(l.invoke_public_static_method(class)?),
            W::End,
        ]);
    } else {
        c.extend([
            W::LocalGet(MEMBER),
            W::LocalGet(2),
            W::LocalGet(PARAMETERS),
            W::Call(l.invoke_model_operation(class)?),
        ]);
    }
    c.extend([W::Return]);
    exceptions::close_catch(c);
    invocation_failure(MEMBER, l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn missing<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::Servlet(ElMethodNotFoundException)),
        W::LocalGet(3),
        c,
    );
}

// Preserve an explicitly supplied array. Otherwise the final formal
// parameter receives a newly allocated array of the declared component type.
fn prepare_tail<R: Read + Seek>(
    class: u32,
    types: u32,
    args: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(CTOR),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(MEMBER),
        W::Call(virtual_call(
            Builtin::ReflectConstructor,
            "getModifiers",
            "()I",
            l,
        )?),
        W::Else,
        W::LocalGet(MEMBER),
        W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
        W::End,
        W::I32Const(crate::java::classfile::VARARGS as i32),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(FIXED),
        W::LocalGet(5),
        cast(args),
        W::ArrayLen,
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(FORMALS),
        cast(types),
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(types),
        W::LocalGet(5),
        cast(args),
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(args),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(1),
        W::End,
        W::LocalGet(FIXED),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(FIXED),
        W::LocalGet(5),
        cast(args),
        W::ArrayLen,
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    missing(l, c);
    c.extend([
        W::End,
        W::LocalGet(PARAMETERS),
        cast(args),
        W::LocalGet(FIXED),
        W::LocalGet(FORMALS),
        cast(types),
        W::LocalGet(FIXED),
        W::ArrayGet(types),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(COMPONENT),
        W::LocalGet(5),
        cast(args),
        W::ArrayLen,
        W::LocalGet(FIXED),
        W::I32Sub,
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(TAIL),
        W::ArraySet(args),
        W::Else,
        W::LocalGet(5),
        cast(args),
        W::ArrayLen,
        W::LocalGet(FIXED),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    missing(l, c);
    c.extend([W::End, W::End]);
    Ok(())
}

fn pack_tail<R: Read + Seek>(
    class: u32,
    args: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(5),
        cast(args),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TAIL),
        W::LocalGet(INDEX),
        W::LocalGet(FIXED),
        W::I32Sub,
        W::LocalGet(1),
        W::LocalGet(5),
        cast(args),
        W::LocalGet(INDEX),
        W::ArrayGet(args),
        W::LocalGet(COMPONENT),
        W::Call(virtual_call(
            CONTEXT,
            "convertToType",
            "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::ReflectArray,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            l,
        )?),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

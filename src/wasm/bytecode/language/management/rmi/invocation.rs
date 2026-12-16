//! Local dynamic RMI stubs. Transport is owned by the supplied RemoteRef.
use super::*;
use crate::wasm::bytecode::{collections, standard};
use wasm_encoder::HeapType;
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const CLASSES: &str = "()[Ljava/lang/Class;";
const CLASS: &str = "()Ljava/lang/Class;";

fn static_call<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(l.call(
        class,
        &MethodRef {
            class: owner.into(),
            name: name.into(),
            descriptor: desc.into(),
        },
        false,
    )?))
}

// Leave either a proxy's handler or null on the stack.
pub(super) fn handler<R: Read + Seek>(
    local: u32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let proxy = "java/lang/reflect/Proxy";
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(local),
        W::Call(l.object_class_function()),
        static_call(class, proxy, "isProxyClass", "(Ljava/lang/Class;)Z", l)?,
        W::End,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(local),
        static_call(
            class,
            proxy,
            "getInvocationHandler",
            "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
            l,
        )?,
        W::Else,
        W::RefNull(super::super::NULL_REF),
        W::End,
    ]);
    Ok(())
}

fn reject<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}

// Locals 0..3 are handler, proxy, method and argument array. 4 is the
// method name, 5..7 scratch references and 8 an array index.
pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let remote = l.classes.load_builtin(builtin(Remote));
    let object = l.classes.load_builtin(Builtin::Object);
    l.classes.load("[Ljava/lang/Class;")?;
    let array = l.classes.reference_array().unwrap();
    let eq = virtual_call(Builtin::String, "equals", EQUALS, l)?;
    nonnull(1, l, c);
    handler(1, class, l, c)?;
    c.extend([W::LocalTee(5), W::RefIsNull]);
    reject("not a proxy", l, c);
    c.extend([W::LocalGet(5), W::LocalGet(0), W::RefEq, W::I32Eqz]);
    reject("handler mismatch", l, c);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Method, "getName", STR, l)?),
        W::LocalSet(4),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            CLASS,
            l,
        )?),
        W::LocalTee(5),
        W::Call(l.class_mirror(object).1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    object_method(class, array, remote, eq, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(4),
        W::Call(word("finalize", l)),
        W::Call(eq),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterCount",
            "()I",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(super::super::NULL_REF),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    l.type_test(remote, c);
    c.push(W::I32Eqz);
    reject("proxy not Remote instance", l, c);
    let params = virtual_call(Builtin::Method, "getParameterTypes", CLASSES, l)?;
    exceptions::open_catch(c);
    c.extend([
        W::Call(l.class_mirror(remote).1),
        W::LocalGet(5),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Method is not Remote: ", l)),
        W::LocalGet(5),
        W::Call(virtual_call(Builtin::Class, "toString", STR, l)?),
        W::Call(word("::", l)),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Method, "toString", STR, l)?),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(6),
    ]);
    let (error, init) = collections::constructor(class, builtin(RemoteException), MESSAGE, l)?;
    c.extend([
        W::StructNewDefault(error),
        W::LocalTee(7),
        W::LocalGet(6),
        W::Call(init),
        W::LocalGet(7),
        W::Throw(exceptions::TAG),
    ]);
    c.push(W::End);
    field(class, 0, 0, c);
    c.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3)]);
    method_hash(class, 2, 6, l, c)?;
    c.extend([
        W::Call(virtual_call(
            builtin(RemoteRef),
            "invoke",
            "(Ljava/rmi/Remote;Ljava/lang/reflect/Method;[Ljava/lang/Object;J)Ljava/lang/Object;",
            l,
        )?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    // Only classes accepted by Proxy.isProxyClass can reach this lookup.
    // Keep the proxy's merged throws clause without retaining every method
    // of every reachable class in the reflection tables.
    let base = l.classes.load_builtin(Builtin::Proxy);
    let (lookup, _) = l.virtual_call_with_hints(
        class,
        &MethodRef {
            class: Builtin::Class.name().into(),
            name: "getMethod".into(),
            descriptor: "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;".into(),
        },
        false,
        Some(crate::wasm::bytecode::reflection::Hint::ClassBound(base)),
        [None; 3],
    )?;
    c.extend([
        W::LocalTee(5),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::LocalGet(5),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::RuntimeException),
        )),
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        W::Call(l.object_class_function()),
        W::LocalGet(4),
        W::LocalGet(2),
        W::Call(params),
        W::Call(lookup),
        W::Call(virtual_call(
            Builtin::Method,
            "getExceptionTypes",
            CLASSES,
            l,
        )?),
        W::LocalSet(6),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(8),
        W::LocalGet(6),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(6),
        cast(array),
        W::LocalGet(8),
        W::ArrayGet(array),
        W::LocalGet(5),
        W::Call(virtual_call(Builtin::Class, "isInstance", EQUALS, l)?),
        W::If(BlockType::Empty),
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(8),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(8),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let (ty, ctor) = collections::constructor(class, builtin(UnexpectedException), NESTED, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(7),
        W::Call(word("unexpected exception", l)),
        W::LocalGet(5),
        W::Call(ctor),
        W::LocalGet(7),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32])
}

fn object_method<R: Read + Seek>(
    class: u32,
    array: u32,
    remote: u32,
    eq: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = virtual_call(Builtin::Class, "getName", STR, l)?;
    let text = virtual_call(builtin(Invocation), "toString", STR, l)?;
    c.extend([
        W::LocalGet(4),
        W::Call(word("hashCode", l)),
        W::Call(eq),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(builtin(Invocation), "hashCode", "()I", l)?),
        static_call(
            class,
            "java/lang/Integer",
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?,
        W::Return,
        W::End,
        W::LocalGet(4),
        W::Call(word("equals", l)),
        W::Call(eq),
        W::If(BlockType::Empty),
    ]);
    nonnull(3, l, c);
    c.extend([
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    c.extend([
        W::End,
        W::LocalGet(3),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalTee(6),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Result(I32)),
        W::I32Const(1),
        W::Else,
    ]);
    handler(6, class, l, c)?;
    c.extend([
        W::LocalTee(7),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Result(I32)),
        W::LocalGet(0),
        W::LocalGet(7),
        W::Call(virtual_call(builtin(Invocation), "equals", EQUALS, l)?),
        W::Else,
        W::I32Const(0),
        W::End,
        W::End,
        static_call(
            class,
            "java/lang/Boolean",
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?,
        W::Return,
        W::End,
        W::LocalGet(4),
        W::Call(word("toString", l)),
        W::Call(eq),
        W::If(BlockType::Empty),
        W::Call(word("Proxy[", l)),
        W::LocalGet(1),
        W::Call(l.object_class_function()),
        W::Call(virtual_call(Builtin::Class, "getInterfaces", CLASSES, l)?),
        W::LocalTee(6),
        cast(array),
        W::ArrayLen,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(6),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalTee(7),
        W::Call(l.class_mirror(remote).1),
        W::RefEq,
        W::LocalGet(6),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32GtU,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::LocalSet(7),
        W::End,
        W::LocalGet(7),
        W::Call(name),
        W::LocalTee(7),
        W::LocalGet(7),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(word(",", l)),
        W::Call(l.concatenate_strings(2)),
        W::Else,
        W::Call(word("", l)),
        W::End,
        W::LocalGet(0),
        W::Call(text),
        W::Call(word("]", l)),
        W::Call(l.concatenate_strings(4)),
        W::Return,
        W::End,
        W::Call(word("unexpected Object method: ", l)),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Method, "toString", STR, l)?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(6),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(6),
        c,
    );
    Ok(())
}

// Both the client handler and the server export table use the JVM name
// and descriptor, including the return type for covariant bridge methods.
pub(super) fn method_hash<R: Read + Seek>(
    class: u32,
    method: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let mt = "java/lang/invoke/MethodType";
    c.extend([
        W::LocalGet(method),
        W::Call(virtual_call(Builtin::Method, "getName", STR, l)?),
        W::LocalGet(method),
        W::Call(virtual_call(Builtin::Method, "getReturnType", CLASS, l)?),
        W::LocalGet(method),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterTypes",
            CLASSES,
            l,
        )?),
        static_call(
            class,
            mt,
            "methodType",
            "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            l,
        )?,
        W::Call(virtual_call(
            Builtin::Language(crate::wasm::bytecode::language::Class::MethodType),
            "toMethodDescriptorString",
            STR,
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    c.extend(standard::text(
        scratch,
        l.runtime_string(),
        l.classes.load("[C")?,
    ));
    c.push(W::Call(l.import(Import::RmiMethodHash)));
    Ok(())
}

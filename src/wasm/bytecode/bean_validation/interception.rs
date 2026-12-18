//! Shared CDI callback for methods that have executable constraints.
//! Keep invocation state in locals so nested validations cannot overwrite it.
use super::*;
use crate::wasm::bytecode::{cdi, exceptions::TAG};

pub(in crate::wasm::bytecode) const DESCRIPTOR: &str =
    "(Ljakarta/interceptor/InvocationContext;)Ljava/lang/Object;";

pub(super) fn invoke<R: Read + Seek>(
    mask: u8,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Bits 0 and 1 enable argument and result checks. Bit 2 selects
    // constructor APIs, which have no receiver before proceed().
    let constructor = mask & 4 != 0;
    let context = Builtin::Cdi(cdi::Class::InvocationContext);
    let groups = l.classes.load("[Ljava/lang/Class;")?;
    let engine = l.builtin_instance(B(Engine));
    let (error, init) =
        collections::constructor(engine, B(ViolationException), "(Ljava/util/Set;)V", l)?;
    const METHOD: u32 = 2;
    const TARGET: u32 = 3;
    const VALUE: u32 = 4;
    const FAILURES: u32 = 5;
    const ERROR_OBJECT: u32 = 6;
    let member = if constructor {
        virtual_call(
            context,
            "getConstructor",
            "()Ljava/lang/reflect/Constructor;",
            l,
        )?
    } else {
        virtual_call(context, "getMethod", "()Ljava/lang/reflect/Method;", l)?
    };
    c.extend([W::LocalGet(1), W::Call(member), W::LocalSet(METHOD)]);
    if !constructor {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                context,
                "getTarget",
                "()Ljava/lang/Object;",
                l,
            )?),
            W::LocalSet(TARGET),
        ]);
    }
    for result in [false, true] {
        if result {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(context, "proceed", "()Ljava/lang/Object;", l)?),
                W::LocalSet(VALUE),
            ]);
        }
        if mask & (if result { 2 } else { 1 }) == 0 {
            continue;
        }
        c.push(W::LocalGet(0));
        if !constructor {
            c.push(W::LocalGet(TARGET));
        }
        c.push(W::LocalGet(METHOD));
        if !result {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    context,
                    "getParameters",
                    "()[Ljava/lang/Object;",
                    l,
                )?),
            ]);
        } else if constructor {
            // AroundConstruct.proceed() can return null. The completed
            // instance is published through getTarget() after construction.
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    context,
                    "getTarget",
                    "()Ljava/lang/Object;",
                    l,
                )?),
            ]);
        } else {
            c.push(W::LocalGet(VALUE));
        }
        let (name, descriptor) = match (constructor, result) {
            (false, false) => (
                "validateParameters",
                "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;[Ljava/lang/Class;)Ljava/util/Set;",
            ),
            (false, true) => (
                "validateReturnValue",
                "(Ljava/lang/Object;Ljava/lang/reflect/Method;Ljava/lang/Object;[Ljava/lang/Class;)Ljava/util/Set;",
            ),
            (true, false) => (
                "validateConstructorParameters",
                "(Ljava/lang/reflect/Constructor;[Ljava/lang/Object;[Ljava/lang/Class;)Ljava/util/Set;",
            ),
            (true, true) => (
                "validateConstructorReturnValue",
                "(Ljava/lang/reflect/Constructor;Ljava/lang/Object;[Ljava/lang/Class;)Ljava/util/Set;",
            ),
        };
        c.extend([
            W::I32Const(0),
            W::ArrayNewDefault(groups),
            W::Call(virtual_call(B(ExecutableValidator), name, descriptor, l)?),
            W::LocalTee(FAILURES),
            W::Call(virtual_call(J(C::Set), "isEmpty", "()Z", l)?),
            W::I32Eqz,
            W::If(EMPTY),
            W::StructNewDefault(error),
            W::LocalTee(ERROR_OBJECT),
            W::LocalGet(FAILURES),
            W::Call(init),
            W::LocalGet(ERROR_OBJECT),
            W::Throw(TAG),
            W::End,
        ]);
    }
    c.push(W::LocalGet(VALUE));
    Ok(vec![PAYLOAD; 5])
}

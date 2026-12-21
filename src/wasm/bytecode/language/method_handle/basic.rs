//! Basic method handles share a cache on their interned signatures. Keep
//! arbitrary reference types and application constants out of the cache.
use super::*;
use crate::wasm::bytecode::exceptions;

// A MethodType can occupy 255 slots. A handle needs a receiver too,
// and an invoker also prepends its target. Each insertion is checked
// separately by the JDK, so the first failing count is always 256.
pub(super) fn check_slots<R: Read + Seek>(
    signature: u32,
    invoker: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let ty = linker.classes.load_builtin(method_type::BUILTIN);
    field(ty, method_type::PARAMETER_SLOTS, signature, code);
    code.extend([
        W::I32Const(if invoker { 253 } else { 254 }),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("bad parameter count 256", linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn create<R: Read + Seek>(
    method: Method,
    caller: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let identity = matches!(method, Method::Identity);
    let constant = matches!(method, Method::Constant);
    let empty = matches!(method, Method::Empty);
    let legacy = l.classes.target_release() <= 21;
    let signature = if constant { 2 } else { 1 };
    let result = signature + 1;
    let cache = signature + 2;
    let ty = l.classes.load_builtin(method_type::BUILTIN);
    nonnull(0, l, c);
    if constant {
        c.extend([
            W::LocalGet(0),
            W::Call(VOID.mirror(l)),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word("void type", l)),
            c,
        );
        c.push(W::End);
        // Convert before testing for zero. In particular a widened Byte
        // must compare as the requested type, and -0.0 must retain its sign.
        value(0, Some(1), l, c)?;
        c.push(W::LocalSet(1));
    }
    if empty {
        c.extend([W::LocalGet(0), W::LocalSet(signature)]);
        check_slots(signature, false, l, c);
        c.extend([
            W::LocalGet(signature),
            W::Call(virtual_call(
                method_type::BUILTIN,
                "returnType",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalSet(0),
        ]);
    } else {
        c.push(W::LocalGet(0));
        let desc = if identity {
            c.push(W::LocalGet(0));
            "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;"
        } else {
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;"
        };
        c.extend([
            W::Call(static_call(
                caller,
                method_type::BUILTIN,
                "methodType",
                desc,
                l,
            )?),
            W::LocalSet(signature),
        ]);
    }
    let may_cache = !constant || legacy;
    if may_cache {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", l)?),
        ]);
        if constant {
            c.push(W::If(BlockType::Result(ValType::I32)));
            value(0, None, l, c)?;
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        if identity || legacy {
            let object = l.classes.load_builtin(Builtin::Object);
            c.extend([W::LocalGet(0), W::Call(l.class_mirror(object).1), W::RefEq]);
            if constant {
                c.extend([W::LocalGet(1), W::RefIsNull, W::I32And]);
            }
            c.push(W::I32Or);
        }
        if empty {
            field(ty, method_type::PARAMETER_SLOTS, signature, c);
            c.extend([W::I32Eqz, W::I32And]);
        }
        c.extend([W::LocalTee(cache), W::If(BlockType::Empty)]);
        field(ty, method_type::BASIC_HANDLE, signature, c);
        c.extend([
            W::LocalTee(result),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    c.push(W::LocalGet(signature));
    if identity {
        c.push(W::RefNull(NULL_REF));
    } else if constant {
        c.push(W::LocalGet(1));
    } else {
        value(0, None, l, c)?;
    }
    c.extend([
        W::I32Const(if identity { IDENTITY } else { 0 }),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(HANDLE)),
    ]);
    if may_cache {
        c.extend([
            W::LocalSet(result),
            W::LocalGet(cache),
            W::If(BlockType::Empty),
            W::LocalGet(signature),
            cast(ty),
            W::LocalGet(result),
            W::StructSet {
                struct_type_index: ty,
                field_index: method_type::BASIC_HANDLE,
            },
            W::End,
            W::LocalGet(result),
        ]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

//! Exception combinators use the same Wasm tag as Java athrow. Only the
//! target belongs inside the try table. Failures in the handler or cleanup
//! must propagate to the caller without re-entering that table.
use super::*;
use crate::wasm::bytecode::exceptions;

pub(super) const THROW_DESC: &str =
    "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;";
pub(super) const CATCH_DESC: &str = "(Ljava/lang/invoke/MethodHandle;Ljava/lang/Class;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;";
const THROW: i32 = combine::END;
const CATCH: i32 = THROW + 1;
const FINALLY: i32 = CATCH + 1;
pub(super) const END: i32 = FINALLY + 1;

fn reject<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(error, linker, code);
    code.push(W::End);
}

fn throwable<R: Read + Seek>(linker: &mut Linker<R>) -> u32 {
    let class = linker.classes.load_builtin(Builtin::Throwable);
    Type::Reference(class).mirror(linker)
}

fn validate_exception<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    code.extend([
        W::Call(throwable(linker)),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?),
        W::I32Eqz,
    ]);
    reject(Builtin::ClassCastException, linker, code);
    Ok(())
}

pub(super) fn thrower<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    validate_exception(linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(static_call(
            owner,
            method_type::BUILTIN,
            "methodType",
            "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::RefNull(NULL_REF),
        W::I32Const(THROW),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(HANDLE)),
    ]);
    Ok(())
}

pub(super) fn create<R: Read + Seek>(
    cleanup: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(HANDLE);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let handler = if cleanup { 1 } else { 2 };
    let (ty, ht, result, start, len, i) = (3, 4, 5, 6, 7, 8);
    let count = virtual_call(method_type::BUILTIN, "parameterCount", "()I", linker)?;
    let returns = virtual_call(
        method_type::BUILTIN,
        "returnType",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let param = virtual_call(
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
    let invalid = Builtin::IllegalArgumentException;
    nonnull(0, linker, code);
    nonnull(handler, linker, code);
    if !cleanup {
        // Java 8 checks only that the handler accepts the supplied class.
        // Later profiles additionally reject raw Class values outside Throwable.
        if linker.classes.target_release() == 8 {
            nonnull(1, linker, code);
        } else {
            validate_exception(linker, code)?;
        }
    }
    field(class, TYPE, 0, code);
    code.extend([W::LocalTee(ty), W::Call(returns), W::LocalSet(result)]);
    field(class, TYPE, handler, code);
    code.extend([
        W::LocalTee(ht),
        W::Call(returns),
        W::LocalGet(result),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(invalid, linker, code);
    code.extend([
        W::LocalGet(ht),
        W::Call(count),
        W::LocalSet(len),
        W::I32Const(1),
        W::LocalSet(start),
    ]);
    if cleanup {
        code.extend([
            W::Call(throwable(linker)),
            W::LocalGet(ht),
            W::I32Const(0),
            W::Call(param),
            W::Call(assignable),
            W::I32Eqz,
        ]);
        reject(invalid, linker, code);
        code.extend([
            W::LocalGet(result),
            W::Call(VOID.mirror(linker)),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(ht),
            W::I32Const(1),
            W::Call(param),
            W::LocalGet(result),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(invalid, linker, code);
        code.extend([W::I32Const(2), W::LocalSet(start), W::End]);
    } else {
        code.extend([W::LocalGet(len), W::I32Eqz]);
        reject(invalid, linker, code);
        code.extend([
            W::LocalGet(ht),
            W::I32Const(0),
            W::Call(param),
            W::LocalGet(1),
            W::Call(assignable),
            W::I32Eqz,
        ]);
        reject(invalid, linker, code);
    }
    // The remaining handler parameters must exactly match a target prefix.
    code.extend([
        W::LocalGet(len),
        W::LocalGet(start),
        W::I32Sub,
        W::LocalTee(len),
        W::LocalGet(ty),
        W::Call(count),
        W::I32GtU,
    ]);
    reject(invalid, linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ht),
        W::LocalGet(i),
        W::LocalGet(start),
        W::I32Add,
        W::Call(param),
        W::LocalGet(ty),
        W::LocalGet(i),
        W::Call(param),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(invalid, linker, code);
    code.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ty),
    ]);
    varargs::fixed(class, code);
    code.extend([
        W::LocalGet(handler),
        W::Call(virtual_call(
            HANDLE,
            "asFixedArity",
            "()Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        if cleanup {
            W::LocalGet(result)
        } else {
            W::LocalGet(1)
        },
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 3,
        },
        W::I32Const(if cleanup { FINALLY } else { CATCH }),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    let mut locals = vec![PAYLOAD; if cleanup { 4 } else { 3 }];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (data, kind, start, target, handler, len, error, result, args, mirror, ht) =
        (3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
    let features = linker.handle_features;
    field(class, KIND, 0, code);
    code.push(W::LocalSet(kind));
    if features.thrower {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(THROW),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalSet(error),
        ]);
        nonnull(error, linker, code);
        code.extend([W::LocalGet(error), W::Throw(exceptions::TAG), W::End]);
    }
    if !features.catching && !features.cleanup {
        return Ok(());
    }
    let dispatch = linker.handle_dispatch();
    code.extend([
        W::LocalGet(kind),
        W::I32Const(CATCH),
        W::I32Sub,
        W::I32Const(2),
        W::I32LtU,
        W::If(BlockType::Empty),
    ]);
    field(class, TARGET, 0, code);
    code.push(W::LocalSet(data));
    for (slot, local) in [(0, target), (1, handler), (2, mirror)] {
        code.extend([
            W::LocalGet(data),
            cast(array),
            W::I32Const(slot),
            W::ArrayGet(array),
            W::LocalSet(local),
        ]);
    }
    code.extend([
        W::I32Const(1),
        W::LocalSet(start),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(target),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(dispatch),
    ]);
    if features.cleanup {
        code.extend([
            W::LocalSet(result),
            W::RefNull(NULL_REF),
            W::LocalSet(error),
            W::LocalGet(kind),
            W::I32Const(FINALLY),
            W::I32Eq,
            W::BrIf(2),
            W::LocalGet(result),
        ]);
    }
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(error));
    if features.catching {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(CATCH),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(mirror),
            W::LocalGet(error),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::BrIf(1),
            W::LocalGet(error),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    if features.cleanup {
        // On failure cleanup gets the default value of the declared result.
        value(mirror, None, linker, code)?;
        code.push(W::LocalSet(result));
    }
    code.push(W::End);
    field(class, TYPE, handler, code);
    code.extend([
        W::LocalTee(ht),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterCount",
            "()I",
            linker,
        )?),
        W::LocalTee(len),
        W::ArrayNewDefault(array),
        W::LocalTee(args),
        cast(array),
        W::I32Const(0),
        W::LocalGet(error),
        W::ArraySet(array),
    ]);
    if features.cleanup {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(FINALLY),
            W::I32Eq,
            W::LocalGet(mirror),
            W::Call(VOID.mirror(linker)),
            W::RefEq,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(2),
            W::LocalSet(start),
            W::LocalGet(args),
            cast(array),
            W::I32Const(1),
            W::LocalGet(result),
            W::ArraySet(array),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(len),
        W::LocalGet(start),
        W::I32Sub,
        W::LocalTee(len),
        W::If(BlockType::Empty),
        W::LocalGet(args),
        cast(array),
        W::LocalGet(start),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::LocalGet(len),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
        W::LocalGet(handler),
        W::LocalGet(args),
        W::LocalGet(ht),
        W::Call(dispatch),
    ]);
    if features.cleanup {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(FINALLY),
            W::I32Eq,
            W::LocalGet(error),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(error),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    code.extend([W::Return, W::End]);
    Ok(())
}

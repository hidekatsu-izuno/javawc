//! A lambda captures arguments when it is returned by another lambda. A new
//! invocation must never mutate that captured map or a caller's bindings.
use super::*;
use crate::wasm::bytecode::concat::word;

const EXPLICIT: &str = "(Ljakarta/el/ELContext;[Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_COPY: &str = "(Ljava/util/Map;)V";

pub(super) fn invoke<R: Read + Seek>(
    class: u32,
    explicit: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !explicit {
        c.push(W::LocalGet(0));
        c.extend(get(class, 2, 0));
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Servlet(ElLambdaExpression),
                "invoke",
                EXPLICIT,
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    const INDEX: u32 = 3;
    const BINDINGS: u32 = 4;
    const ITERATOR: u32 = 5;
    const NAME: u32 = 6;
    const RESULT: u32 = 7;
    let (ty, init) = collections::constructor(class, Builtin::Collections(C::HashMap), "()V", l)?;
    let put_all = virtual_call(MAP, "putAll", MAP_COPY, l)?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(BINDINGS),
        W::Call(init),
    ]);
    // Only lambdas returned from an enclosing expression need a capture map.
    c.extend(get(class, 3, 0));
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BINDINGS),
    ]);
    c.extend(get(class, 3, 0));
    c.extend([W::Call(put_all), W::End]);
    c.extend(get(class, 0, 0));
    c.extend([
        W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(NAME),
    ]);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::Servlet(ElException)),
        [
            W::Call(word("Missing lambda argument: ", l)),
            W::LocalGet(NAME),
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(BINDINGS),
        W::LocalGet(NAME),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(BINDINGS),
        W::Call(virtual_call(CONTEXT, "enterLambdaScope", MAP_COPY, l)?),
    ]);
    let exit = virtual_call(CONTEXT, "exitLambdaScope", "()V", l)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend(get(class, 1, 0));
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Servlet(ElValueExpression),
            "getValue",
            "(Ljakarta/el/ELContext;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(RESULT),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
    c.extend(get(class, 3, RESULT));
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        cast(class),
        W::StructNewDefault(ty),
        set(class, 3),
    ]);
    c.extend(get(class, 3, RESULT));
    c.extend([W::Call(init), W::End]);
    c.extend(get(class, 3, RESULT));
    c.extend([W::LocalGet(BINDINGS), W::Call(put_all), W::End]);
    // Exit outside the catch region, including when exitLambdaScope itself throws.
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(RESULT),
        W::LocalGet(1),
        W::Call(exit),
        W::LocalGet(RESULT),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        W::Call(exit),
        W::LocalGet(RESULT),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD])
}

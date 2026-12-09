//! Collection and List default methods that dispatch through Java callbacks.

use super::*;
use crate::wasm::bytecode::{documents::nonnull, streams};

pub(super) fn generated_array<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let apply = invoke(
        linker,
        "java/util/function/IntFunction",
        "apply",
        "(I)Ljava/lang/Object;",
        true,
    )?;
    let to_array = call(
        linker,
        Collection,
        "toArray",
        super::super::empty::TYPED_ARRAY,
    )?;
    nonnull(1, linker, &mut code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::Call(apply),
    ]);
    linker.checked_cast(array, 2, &mut code);
    code.extend([W::Call(to_array), W::End]);
    Ok(Body::new([PAYLOAD], code))
}

pub(super) fn remove_if<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let test = invoke(linker, "java/util/function/Predicate", "test", ADD, true)?;
    let iterate = call(linker, Collection, "iterator", ITERATOR)?;
    let has_next = call(linker, Iterator, "hasNext", "()Z")?;
    let next = call(linker, Iterator, "next", ELEMENT)?;
    let remove = call(linker, Iterator, "remove", "()V")?;
    nonnull(1, linker, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(iterate),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(next),
        W::Call(test),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(remove),
        W::I32Const(1),
        W::LocalSet(3),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, ValType::I32], code))
}

pub(super) fn replace_all<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let apply = invoke(
        linker,
        "java/util/function/UnaryOperator",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        true,
    )?;
    let iterate = call(linker, List, "listIterator", LIST_ITERATOR)?;
    let has_next = call(linker, Iterator, "hasNext", "()Z")?;
    let next = call(linker, Iterator, "next", ELEMENT)?;
    let set = call(linker, ListIterator, "set", ELEMENT_VOID)?;
    nonnull(1, linker, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(iterate),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(next),
        W::Call(apply),
        W::Call(set),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD], code))
}

pub(super) fn sort<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const STREAM: &str = "Ljava/util/stream/Stream;";
    let array_to_stream = linker.call(
        class,
        &MethodRef {
            class: Builtin::Streams(streams::Class::Arrays).name().into(),
            name: "stream".into(),
            descriptor: format!("([Ljava/lang/Object;){STREAM}"),
        },
        false,
    )?;
    let array = arrays(linker)?;
    let to_array = call(linker, Collection, "toArray", TO_ARRAY)?;
    let stream = Builtin::Streams(streams::Class::Stream);
    let natural = invoke(
        linker,
        stream.name(),
        "sorted",
        &format!("(){STREAM}"),
        true,
    )?;
    let compare = invoke(
        linker,
        stream.name(),
        "sorted",
        &format!("(Ljava/util/Comparator;){STREAM}"),
        true,
    )?;
    let sorted_array = invoke(linker, stream.name(), "toArray", TO_ARRAY, true)?;
    let iterate = call(linker, List, "listIterator", LIST_ITERATOR)?;
    let next = call(linker, Iterator, "next", ELEMENT)?;
    let set = call(linker, ListIterator, "set", ELEMENT_VOID)?;
    const SORTED: u32 = 2;
    const ITERATOR: u32 = 3;
    const INDEX: u32 = 4;
    code.extend([
        W::LocalGet(0),
        W::Call(to_array),
        W::Call(array_to_stream),
        W::LocalSet(SORTED),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(SORTED),
        W::Call(natural),
        W::Else,
        W::LocalGet(SORTED),
        W::LocalGet(1),
        W::Call(compare),
        W::End,
        W::Call(sorted_array),
        W::LocalSet(SORTED),
        W::LocalGet(0),
        W::Call(iterate),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(SORTED),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
        W::Drop,
        W::LocalGet(ITERATOR),
        W::LocalGet(SORTED),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(set),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD, PAYLOAD, ValType::I32], code))
}

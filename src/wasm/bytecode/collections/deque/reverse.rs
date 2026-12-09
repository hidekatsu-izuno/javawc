use super::super::list::abstract_methods::{Bulk, Method as CollectionMethod};
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Bridge,
    Delegate(&'static str, &'static str),
    Add,
    Each,
    Common(CollectionMethod),
    ToArray(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Deque, "reversed", REVERSE) => Self::Create,
        (Deque, "reversed", SEQUENCED) => Self::Bridge,
        (ReversedDeque, "addFirst" | "push", PUSH) => Self::Delegate("addLast", PUSH),
        (ReversedDeque, "addLast", PUSH) => Self::Delegate("addFirst", PUSH),
        (ReversedDeque, "add", ADD) => Self::Add,
        (ReversedDeque, "offer" | "offerLast", ADD) => Self::Delegate("offerFirst", ADD),
        (ReversedDeque, "offerFirst", ADD) => Self::Delegate("offerLast", ADD),
        (ReversedDeque, "removeFirst" | "remove" | "pop", NEXT) => Self::Delegate("removeLast", NEXT),
        (ReversedDeque, "removeLast", NEXT) => Self::Delegate("removeFirst", NEXT),
        (ReversedDeque, "poll" | "pollFirst", NEXT) => Self::Delegate("pollLast", NEXT),
        (ReversedDeque, "pollLast", NEXT) => Self::Delegate("pollFirst", NEXT),
        (ReversedDeque, "element" | "getFirst", NEXT) => Self::Delegate("getLast", NEXT),
        (ReversedDeque, "getLast", NEXT) => Self::Delegate("getFirst", NEXT),
        (ReversedDeque, "peek" | "peekFirst", NEXT) => Self::Delegate("peekLast", NEXT),
        (ReversedDeque, "peekLast", NEXT) => Self::Delegate("peekFirst", NEXT),
        (ReversedDeque, "removeFirstOccurrence", ADD) => Self::Delegate("removeLastOccurrence", ADD),
        (ReversedDeque, "removeLastOccurrence", ADD) => Self::Delegate("removeFirstOccurrence", ADD),
        (ReversedDeque, "remove", ADD) => Self::Common(CollectionMethod::Contains(true)),
        (ReversedDeque, "contains", ADD) => Self::Delegate("contains", ADD),
        (ReversedDeque, "containsAll", COLLECTION) => Self::Delegate("containsAll", COLLECTION),
        (ReversedDeque, "size", "()I") => Self::Delegate("size", "()I"),
        (ReversedDeque, "isEmpty", "()Z") => Self::Delegate("isEmpty", "()Z"),
        (ReversedDeque, "clear", "()V") => Self::Delegate("clear", "()V"),
        (ReversedDeque, "iterator", ITERATOR) => Self::Delegate("descendingIterator", ITERATOR),
        (ReversedDeque, "descendingIterator", ITERATOR) => Self::Delegate("iterator", ITERATOR),
        (ReversedDeque, "forEach", EACH) => Self::Each,
        (ReversedDeque, "addAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Add)),
        (ReversedDeque, "removeAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Remove)),
        (ReversedDeque, "retainAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Retain)),
        (ReversedDeque, "toString", "()Ljava/lang/String;") => Self::Common(CollectionMethod::Text),
        (ReversedDeque, "toArray", ARRAY | TYPED_ARRAY) => Self::ToArray(descriptor == TYPED_ARRAY),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Bridge => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create => {
                let view = linker.builtin_instance(Builtin::Collections(ReversedDeque));
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(view)),
                    W::If(BlockType::Empty),
                ]);
                read(view, 0, 0, code);
                code.extend([W::Return, W::End]);
                code.extend([W::LocalGet(0), W::StructNew(view)]);
            }
            Self::Bridge => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(class, Deque, "reversed", REVERSE, linker)?),
                ]);
            }
            Self::Delegate(name, descriptor) => delegate(class, name, descriptor, linker, code)?,
            Self::Add => {
                delegate(class, "addFirst", PUSH, linker, code)?;
                code.push(W::I32Const(1));
            }
            Self::Each => return each(class, linker, code),
            Self::Common(method) => return method.emit_instructions(class, linker, code),
            Self::ToArray(typed) => return to_array(class, typed, linker, code),
        }
        Ok(Vec::new())
    }
}

fn delegate<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, 0, 0, code);
    if matches!(descriptor, PUSH | ADD | COLLECTION) {
        code.push(W::LocalGet(1));
    }
    code.push(W::Call(virtual_method(
        class, Deque, name, descriptor, linker,
    )?));
    Ok(())
}

fn each<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    delegate(class, "descendingIterator", ITERATOR, linker, code)?;
    let has_next = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let accept = iteration::consumer(linker)?;
    code.extend([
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
        W::Call(accept),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn to_array<R: Read + Seek>(
    class: u32,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let storage = Layout::load(linker)?.storage;
    let start = if typed { 2 } else { 1 };
    let (array, size, left, right, item, output) =
        (start, start + 1, start + 2, start + 3, start + 4, start + 5);
    if typed {
        nonnull(1, linker, code);
        read(class, 0, 0, code);
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::Call(virtual_method(
                class,
                Deque,
                "toArray",
                TYPED_ARRAY,
                linker,
            )?),
        ]);
    } else {
        delegate(class, "toArray", ARRAY, linker, code)?;
    }
    code.extend([
        W::LocalTee(array),
        cast(storage),
        W::ArrayLen,
        W::LocalTee(size),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(right),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(left),
        W::LocalGet(right),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(left),
        W::ArrayGet(storage),
        W::LocalSet(item),
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(left),
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(right),
        W::ArrayGet(storage),
        W::ArraySet(storage),
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(right),
        W::LocalGet(item),
        W::ArraySet(storage),
        W::LocalGet(left),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(left),
        W::LocalGet(right),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(right),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let locals = [PAYLOAD, ValType::I32, ValType::I32, ValType::I32, PAYLOAD];
    if typed {
        code.extend([
            W::LocalGet(size),
            W::LocalGet(1),
            cast(storage),
            W::ArrayLen,
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(array),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::LocalSet(output),
        ]);
        code.extend([
            W::LocalGet(array),
            W::I32Const(0),
            W::LocalGet(output),
            W::I32Const(0),
            W::LocalGet(size),
            W::Call(java_array_copy(class, linker)?),
        ]);
        terminate_array(storage, output, size, code);
        code.push(W::LocalGet(output));
        Ok(locals.into_iter().chain([PAYLOAD]).collect())
    } else {
        code.push(W::LocalGet(array));
        Ok(locals.to_vec())
    }
}

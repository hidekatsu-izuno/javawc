//! Live dynamically checked collection views and traversal adapters.

mod sorted;

use super::*;
use crate::java::classfile::STATIC;
use crate::wasm::bytecode::{
    arrays::Helper as ArrayHelper,
    collections::{checked_type, sorted_set::COMPARATOR},
    documents::{nonnull, virtual_call},
    sam::UNARY_OPERATOR,
};

const BASE: u32 = 0;
const TYPE: u32 = 1;
const ARRAY_PROTOTYPE: u32 = 2;
const COLLECTION_FACTORY: &str = "(Ljava/util/Collection;Ljava/lang/Class;)Ljava/util/Collection;";
const LIST_FACTORY: &str = "(Ljava/util/List;Ljava/lang/Class;)Ljava/util/List;";
const SET_FACTORY: &str = "(Ljava/util/Set;Ljava/lang/Class;)Ljava/util/Set;";
const SORTED_FACTORY: &str = "(Ljava/util/SortedSet;Ljava/lang/Class;)Ljava/util/SortedSet;";
const NAVIGABLE_FACTORY: &str =
    "(Ljava/util/NavigableSet;Ljava/lang/Class;)Ljava/util/NavigableSet;";
const CLASS: &str = "()Ljava/lang/Class;";
const STRING: &str = "()Ljava/lang/String;";
const STREAM: &str = "()Ljava/util/stream/Stream;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const CHECKED_ELEMENT: &str = " element into collection with element type ";
const APPLY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[PAYLOAD; 2];
pub(in crate::wasm::bytecode::collections) const VIEW_FIELDS: &[ValType] = &[PAYLOAD; 3];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(Class),
    Delegate(Builtin, &'static str, &'static str),
    Write(Class, &'static str, &'static str, u32),
    AddAll(bool),
    Iterator(Option<bool>),
    SubList(bool),
    ReplaceAll,
    Apply,
    Sorted(sorted::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "checkedCollection", COLLECTION_FACTORY) => Self::Factory(CheckedCollection),
        (Collections, "checkedQueue", "(Ljava/util/Queue;Ljava/lang/Class;)Ljava/util/Queue;") => Self::Factory(CheckedQueue),
        (CheckedQueue, "offer", ADD) => Self::Write(Queue, "offer", ADD, 1),
        (CheckedQueue, "peek", ELEMENT) => Self::Delegate(Builtin::Collections(Queue), "peek", ELEMENT),
        (CheckedQueue, "element", ELEMENT) => Self::Delegate(Builtin::Collections(Queue), "element", ELEMENT),
        (CheckedQueue, "poll", ELEMENT) => Self::Delegate(Builtin::Collections(Queue), "poll", ELEMENT),
        (CheckedQueue, "remove", ELEMENT) => Self::Delegate(Builtin::Collections(Queue), "remove", ELEMENT),
        (Collections, "checkedList", LIST_FACTORY) => Self::Factory(CheckedList),
        (Collections, "checkedSet", SET_FACTORY) => Self::Factory(CheckedSet),
        (Collections, "checkedSortedSet", SORTED_FACTORY) => Self::Factory(CheckedSortedSet),
        (Collections, "checkedNavigableSet", NAVIGABLE_FACTORY) => Self::Factory(CheckedNavigableSet),
        (CheckedCollection, "size", "()I") => Self::Delegate(Builtin::Collections(Collection), "size", "()I"),
        (CheckedCollection, "isEmpty", "()Z") => Self::Delegate(Builtin::Collections(Collection), "isEmpty", "()Z"),
        (CheckedCollection, "contains", ADD) => Self::Delegate(Builtin::Collections(Collection), "contains", ADD),
        (CheckedCollection, "containsAll", ADD_ALL) => Self::Delegate(Builtin::Collections(Collection), "containsAll", ADD_ALL),
        (CheckedCollection, "remove", ADD) => Self::Delegate(Builtin::Collections(Collection), "remove", ADD),
        (CheckedCollection, "removeAll", ADD_ALL) => Self::Delegate(Builtin::Collections(Collection), "removeAll", ADD_ALL),
        (CheckedCollection, "retainAll", ADD_ALL) => Self::Delegate(Builtin::Collections(Collection), "retainAll", ADD_ALL),
        (CheckedCollection, "clear", "()V") => Self::Delegate(Builtin::Collections(Collection), "clear", "()V"),
        (CheckedCollection, "toArray", TO_ARRAY) => Self::Delegate(Builtin::Collections(Collection), "toArray", TO_ARRAY),
        (CheckedCollection, "toArray", TYPED_ARRAY) => Self::Delegate(Builtin::Collections(Collection), "toArray", TYPED_ARRAY),
        (CheckedCollection, "toArray", GENERATED_ARRAY) => Self::Delegate(Builtin::Collections(Collection), "toArray", GENERATED_ARRAY),
        (CheckedCollection, "toString", STRING) => Self::Delegate(Builtin::Object, "toString", STRING),
        (CheckedCollection, "forEach", EACH) => Self::Delegate(Builtin::Collections(Iterable), "forEach", EACH),
        (CheckedCollection, "removeIf", REMOVE_IF) => Self::Delegate(Builtin::Collections(Collection), "removeIf", REMOVE_IF),
        (CheckedCollection, "spliterator", SPLIT) => Self::Delegate(Builtin::Collections(Collection), "spliterator", SPLIT),
        (CheckedCollection, "stream", STREAM) => Self::Delegate(Builtin::Collections(Collection), "stream", STREAM),
        (CheckedCollection, "parallelStream", STREAM) => Self::Delegate(Builtin::Collections(Collection), "parallelStream", STREAM),
        (CheckedCollection, "iterator", ITERATOR) => Self::Iterator(None),
        (CheckedCollection, "add", ADD) => Self::Write(Collection, "add", ADD, 1),
        (CheckedCollection, "addAll", ADD_ALL) => Self::AddAll(false),
        (CheckedList | CheckedSet | CheckedQueue, "equals", ADD) => Self::Delegate(Builtin::Object, "equals", ADD),
        (CheckedList | CheckedSet | CheckedQueue, "hashCode", "()I") => Self::Delegate(Builtin::Object, "hashCode", "()I"),
        (CheckedSortedSet, "comparator", COMPARATOR) => Self::Delegate(Builtin::Collections(SortedSet), "comparator", COMPARATOR),
        (CheckedSortedSet, "first", ELEMENT) => Self::Delegate(Builtin::Collections(SortedSet), "first", ELEMENT),
        (CheckedSortedSet, "last", ELEMENT) => Self::Delegate(Builtin::Collections(SortedSet), "last", ELEMENT),
        (CheckedNavigableSet, "lower", APPLY) => Self::Delegate(Builtin::Collections(NavigableSet), "lower", APPLY),
        (CheckedNavigableSet, "floor", APPLY) => Self::Delegate(Builtin::Collections(NavigableSet), "floor", APPLY),
        (CheckedNavigableSet, "ceiling", APPLY) => Self::Delegate(Builtin::Collections(NavigableSet), "ceiling", APPLY),
        (CheckedNavigableSet, "higher", APPLY) => Self::Delegate(Builtin::Collections(NavigableSet), "higher", APPLY),
        (CheckedNavigableSet, "pollFirst", ELEMENT) => Self::Delegate(Builtin::Collections(NavigableSet), "pollFirst", ELEMENT),
        (CheckedNavigableSet, "pollLast", ELEMENT) => Self::Delegate(Builtin::Collections(NavigableSet), "pollLast", ELEMENT),
        (CheckedList, "get", GET) => Self::Delegate(Builtin::Collections(List), "get", GET),
        (CheckedList, "remove", GET) => Self::Delegate(Builtin::Collections(List), "remove", GET),
        (CheckedList, "indexOf", QUERY) => Self::Delegate(Builtin::Collections(List), "indexOf", QUERY),
        (CheckedList, "lastIndexOf", QUERY) => Self::Delegate(Builtin::Collections(List), "lastIndexOf", QUERY),
        (CheckedList, "set", SET) => Self::Write(List, "set", SET, 2),
        (CheckedList, "add", ADD_AT) => Self::Write(List, "add", ADD_AT, 2),
        (CheckedList, "addAll", ADD_ALL_AT) => Self::AddAll(true),
        (CheckedList, "listIterator", LIST_ITERATOR) => Self::Iterator(Some(false)),
        (CheckedList, "listIterator", LIST_ITERATOR_AT) => Self::Iterator(Some(true)),
        (CheckedList | CheckedRandomAccessList, "subList", SUB_LIST) => Self::SubList(class == CheckedRandomAccessList),
        (CheckedList, "sort", SORT) => Self::Delegate(Builtin::Collections(List), "sort", SORT),
        (CheckedList, "replaceAll", REPLACE_ALL) => Self::ReplaceAll,
        (CheckedIterator | CheckedListIterator, "hasNext", "()Z") => Self::Delegate(Builtin::Collections(Iterator), "hasNext", "()Z"),
        (CheckedIterator | CheckedListIterator, "next", ELEMENT) => Self::Delegate(Builtin::Collections(Iterator), "next", ELEMENT),
        (CheckedIterator | CheckedListIterator, "remove", "()V") => Self::Delegate(Builtin::Collections(Iterator), "remove", "()V"),
        (CheckedIterator | CheckedListIterator, "forEachRemaining", EACH) => Self::Delegate(Builtin::Collections(Iterator), "forEachRemaining", EACH),
        (CheckedListIterator, "hasPrevious", "()Z") => Self::Delegate(Builtin::Collections(ListIterator), "hasPrevious", "()Z"),
        (CheckedListIterator, "previous", ELEMENT) => Self::Delegate(Builtin::Collections(ListIterator), "previous", ELEMENT),
        (CheckedListIterator, "nextIndex", "()I") => Self::Delegate(Builtin::Collections(ListIterator), "nextIndex", "()I"),
        (CheckedListIterator, "previousIndex", "()I") => Self::Delegate(Builtin::Collections(ListIterator), "previousIndex", "()I"),
        (CheckedListIterator, "set", ELEMENT_VOID) => Self::Write(ListIterator, "set", ELEMENT_VOID, 1),
        (CheckedListIterator, "add", ELEMENT_VOID) => Self::Write(ListIterator, "add", ELEMENT_VOID, 1),
        (CheckedListOperator, "apply", APPLY) => Self::Apply,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| sorted::Method::operation(class, name, descriptor).map(Self::Sorted))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(sorted::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory(_) => PUBLIC | STATIC,
            Self::Sorted(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Delegate(_, _, GENERATED_ARRAY)) {
            11
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Sorted(method) => return method.emit(class, linker, code),
            Self::Factory(view) => {
                for (argument, label) in [(0, "c"), (1, "type")] {
                    code.extend([W::LocalGet(argument), W::RefIsNull, W::If(BlockType::Empty)]);
                    let message = concat::word(label, linker);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        W::Call(message),
                        &mut code,
                    );
                    code.push(W::End);
                }
                if view == CheckedList {
                    let random = linker
                        .classes
                        .load_builtin(Builtin::Collections(RandomAccess));
                    code.push(W::LocalGet(0));
                    linker.type_test(random, &mut code);
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::RefNull(NULL_REF),
                        W::StructNew(instance(CheckedRandomAccessList, linker)),
                        W::Else,
                    ]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::StructNew(instance(view, linker)),
                ]);
                if view == CheckedList {
                    code.push(W::End);
                }
                vec![]
            }
            Self::Delegate(owner, name, descriptor) => {
                if name == "equals" {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::I32Const(1),
                        W::Return,
                        W::End,
                    ]);
                }
                code.extend(get(class, BASE, 0));
                let arguments = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                vec![]
            }
            Self::Write(owner, name, descriptor, element) => {
                check(class, element, element + 1, linker, &mut code)?;
                code.extend(get(class, BASE, 0));
                code.extend((1..=element).map(W::LocalGet));
                code.push(W::Call(call(linker, owner, name, descriptor)?));
                vec![PAYLOAD; 2]
            }
            Self::AddAll(indexed) => add_all(class, indexed, linker, &mut code)?,
            Self::Iterator(index) => {
                if index == Some(false) {
                    code.extend([
                        W::LocalGet(0),
                        W::I32Const(0),
                        W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
                    ]);
                } else {
                    code.extend(get(class, BASE, 0));
                    if index == Some(true) {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
                        ]);
                        code.extend(get(class, TYPE, 0));
                        code.push(W::StructNew(instance(CheckedListIterator, linker)));
                    } else {
                        code.extend([
                            W::Call(call(linker, Collection, "iterator", ITERATOR)?),
                            W::StructNew(instance(CheckedIterator, linker)),
                        ]);
                    }
                }
                vec![]
            }
            Self::SubList(random) => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(call(linker, List, "subList", SUB_LIST)?),
                ]);
                code.extend(get(class, TYPE, 0));
                let view = if random {
                    CheckedRandomAccessList
                } else {
                    CheckedList
                };
                code.extend([W::RefNull(NULL_REF), W::StructNew(instance(view, linker))]);
                vec![]
            }
            Self::ReplaceAll => {
                nonnull(1, linker, &mut code);
                code.extend(get(class, BASE, 0));
                code.push(W::LocalGet(1));
                code.extend(get(class, TYPE, 0));
                code.extend([
                    W::StructNew(instance(CheckedListOperator, linker)),
                    W::Call(call(linker, List, "replaceAll", REPLACE_ALL)?),
                ]);
                vec![]
            }
            Self::Apply => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Sam(UNARY_OPERATOR),
                        "apply",
                        APPLY,
                        linker,
                    )?),
                    W::LocalSet(2),
                ]);
                check(class, 2, 3, linker, &mut code)?;
                code.push(W::LocalGet(2));
                vec![PAYLOAD; 3]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Collections(class))
}

fn check<R: Read + Seek>(
    class: u32,
    element: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, TYPE, 0));
    code.push(W::LocalSet(scratch));
    checked_type::insert(element, scratch, CHECKED_ELEMENT, linker, code)
}

fn add_all<R: Read + Seek>(
    class: u32,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let collection = if indexed { 2 } else { 1 };
    let copied = collection + 1;
    let element = copied + 1;
    let expected = element + 1;
    let index = expected + 2;
    let length = index + 1;
    let array = arrays(linker)?;
    Snapshot {
        source: collection,
        result: copied,
        temporary: element,
        converted: expected + 1,
        length,
        storage: array,
    }
    .emit(class, linker, code)?;
    code.extend([
        W::LocalGet(copied),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    // Check every element before asking the backing collection to mutate.
    code.extend(get(class, TYPE, 0));
    code.extend([
        W::LocalSet(expected),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(copied),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(element),
    ]);
    checked_type::insert(element, expected, CHECKED_ELEMENT, linker, code)?;
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(get(class, BASE, 0));
    if indexed {
        code.push(W::LocalGet(1));
    }
    code.extend([
        W::I32Const(0),
        W::LocalGet(copied),
        W::StructNew(instance(ArraysList, linker)),
        W::Call(call(
            linker,
            if indexed { List } else { Collection },
            "addAll",
            if indexed { ADD_ALL_AT } else { ADD_ALL },
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

struct Snapshot {
    source: u32,
    result: u32,
    temporary: u32,
    converted: u32,
    length: u32,
    storage: u32,
}

impl Snapshot {
    fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let Self {
            source,
            result,
            temporary,
            converted,
            length,
            storage,
        } = self;
        self.prototype(class, linker, code)?;
        let get_class = virtual_call(Builtin::Object, "getClass", CLASS, linker)?;
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(source),
            W::LocalGet(temporary),
            W::Call(call(linker, Collection, "toArray", TYPED_ARRAY)?),
            W::LocalTee(result),
            W::Call(get_class),
            W::LocalGet(temporary),
            W::Call(get_class),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(temporary),
            W::LocalGet(result),
            cast(storage),
            W::ArrayLen,
            W::LocalTee(length),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::LocalSet(converted),
            W::LocalGet(result),
            W::I32Const(0),
            W::LocalGet(converted),
            W::I32Const(0),
            W::LocalGet(length),
            W::Call(arraycopy(linker)?),
            W::LocalGet(converted),
            W::LocalSet(result),
            W::End,
            W::Br(2),
        ]);
        exceptions::close_catch(code);
        let array_store = linker.exception(Builtin::ArrayStoreException);
        code.extend([
            W::LocalTee(temporary),
            W::RefTestNonNull(HeapType::Concrete(array_store)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(temporary),
            W::Throw(TAG),
            W::End,
            // The element check on this private copy supplies the detailed exception.
            W::LocalGet(source),
            W::Call(call(linker, Collection, "toArray", TO_ARRAY)?),
            W::Call(linker.array_helper(ArrayHelper::Clone)),
            W::LocalSet(result),
            W::End,
        ]);
        Ok(())
    }

    fn prototype<R: Read + Seek>(
        &self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend(get(class, ARRAY_PROTOTYPE, 0));
        code.extend([
            W::LocalTee(self.temporary),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(get(class, TYPE, 0));
        code.extend([
            W::I32Const(0),
            W::Call(linker.call(
                class,
                &MethodRef {
                    class: Builtin::ReflectArray.name().into(),
                    name: "newInstance".into(),
                    descriptor: "(Ljava/lang/Class;I)Ljava/lang/Object;".into(),
                },
                false,
            )?),
        ]);
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        linker.checked_cast(object_array, self.temporary, code);
        code.extend([
            W::LocalTee(self.temporary),
            set(class, ARRAY_PROTOTYPE),
            W::End,
        ]);
        Ok(())
    }
}

//! Live reverse-order views over the public List and ListIterator operations.

pub(in crate::wasm::bytecode::collections) mod array;
mod iterator;

use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::sam::{COMPARABLE, COMPARATOR};

use super::{
    abstract_methods::{Bulk, Method as Common},
    *,
};

const REVERSED: &str = "()Ljava/util/List;";
const SEQUENCED: &str = "()Ljava/util/SequencedCollection;";
const GENERATED: &str = "(Ljava/util/function/IntFunction;)[Ljava/lang/Object;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)I";
const BASE: u32 = 0;
const MODIFIABLE: u32 = 1;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];
pub(in crate::wasm::bytecode::collections) const CURSOR_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Bridge,
    Base,
    Delegate(&'static str, &'static str, bool),
    Insert,
    Indexed(&'static str, &'static str),
    Index(bool),
    AddAll(bool),
    Common(Common, bool),
    Each,
    Iterator(iterator::Operation),
    ToArray(array::Operation),
    SubList,
    Spliterator,
    Sort,
    Compare,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (List | CopyOnWriteArrayList | ImmutableList | List12 | ListN, "reversed", REVERSED) => Self::Create(matches!(class, List | CopyOnWriteArrayList)),
        (List, "reversed", SEQUENCED) => Self::Bridge,
        (ReversedList, "reversed", REVERSED) => Self::Base,
        (ReversedList, "size", "()I") => Self::Delegate("size", "()I", false),
        (ReversedList, "isEmpty", "()Z") => Self::Delegate("isEmpty", "()Z", false),
        (ReversedList, "contains", ADD) => Self::Delegate("contains", ADD, false),
        (ReversedList, "containsAll", ADD_ALL) => Self::Delegate("containsAll", ADD_ALL, false),
        (ReversedList, "clear", "()V") => Self::Delegate("clear", "()V", true),
        (ReversedList, "removeIf", REMOVE_IF) => Self::Delegate("removeIf", REMOVE_IF, true),
        (ReversedList, "replaceAll", REPLACE_ALL) => Self::Delegate("replaceAll", REPLACE_ALL, true),
        (ReversedList, "add", ADD) => Self::Insert,
        (ReversedList, "add", ADD_AT) => Self::Indexed("add", ADD_AT),
        (ReversedList, "get", GET) => Self::Indexed("get", GET),
        (ReversedList, "remove", GET) => Self::Indexed("remove", GET),
        (ReversedList, "set", SET) => Self::Indexed("set", SET),
        (ReversedList, "indexOf" | "lastIndexOf", QUERY) => Self::Index(name == "lastIndexOf"),
        (ReversedList, "addAll", ADD_ALL | ADD_ALL_AT) => Self::AddAll(descriptor == ADD_ALL_AT),
        (ReversedList, "remove", ADD) => Self::Common(Common::Contains(true), true),
        (ReversedList, "removeAll", ADD_ALL) => Self::Common(Common::Bulk(Bulk::Remove), true),
        (ReversedList, "retainAll", ADD_ALL) => Self::Common(Common::Bulk(Bulk::Retain), true),
        (ReversedList, "equals", ADD) => Self::Common(Common::Equals, false),
        (ReversedList, "hashCode", "()I") => Self::Common(Common::Hash, false),
        (ReversedList, "toString", "()Ljava/lang/String;") => Self::Common(Common::Text, false),
        (ReversedList, "forEach", EACH) => Self::Each,
        (ReversedList, "toArray", TO_ARRAY) => Self::ToArray(array::Operation::Plain),
        (ReversedList, "toArray", TYPED_ARRAY) => Self::ToArray(array::Operation::Typed),
        (ReversedList, "toArray", GENERATED) => Self::ToArray(array::Operation::Generated),
        (ReversedList, "subList", SUB_LIST) => Self::SubList,
        (ReversedList, "sort", SORT) => Self::Sort,
        (ReversedList, "spliterator", SPLIT) => Self::Spliterator,
        (ReversedListOrdering, "compare", COMPARE) => Self::Compare,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| iterator::Operation::operation(class, name, descriptor).map(Self::Iterator))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(iterator::Operation::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Bridge) {
            PUBLIC | BRIDGE | SYNTHETIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if matches!(self, Self::Each) {
            return for_each(linker, code, false);
        }
        if matches!(
            self,
            Self::Delegate(_, _, true)
                | Self::Indexed("add" | "remove" | "set", _)
                | Self::Insert
                | Self::AddAll(_)
                | Self::Common(_, true)
                | Self::Sort
        ) {
            check_modifiable(class, 0, linker, &mut code);
        }
        let locals = match self {
            Self::Create(modifiable) => {
                emit_create(modifiable, linker, &mut code);
                Vec::new()
            }
            Self::Bridge => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, List, "reversed", REVERSED)?),
                ]);
                Vec::new()
            }
            Self::Base => {
                code.extend(get(class, BASE, 0));
                Vec::new()
            }
            Self::Delegate(name, descriptor, _) => {
                code.extend(get(class, BASE, 0));
                if descriptor != "()I" && descriptor != "()Z" && descriptor != "()V" {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call(linker, List, name, descriptor)?));
                Vec::new()
            }
            Self::Insert => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Call(call(linker, List, "add", ADD_AT)?),
                    W::I32Const(1),
                ]);
                Vec::new()
            }
            Self::Indexed(name, descriptor) => indexed(class, name, descriptor, linker, &mut code)?,
            Self::Index(last) => index(class, last, linker, &mut code)?,
            Self::AddAll(indexed) => array::add_all(class, indexed, linker, &mut code)?,
            Self::Iterator(operation) => operation.emit(class, linker, &mut code)?,
            Self::ToArray(operation) => operation.emit(class, linker, &mut code)?,
            Self::Common(method, _) => method.emit_instructions(class, linker, &mut code)?,
            Self::SubList => sub_list(class, linker, &mut code)?,
            Self::Sort => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::StructNew(
                        linker.builtin_instance(Builtin::Collections(ReversedListOrdering)),
                    ),
                    W::Call(call(linker, List, "sort", SORT)?),
                ]);
                Vec::new()
            }
            Self::Compare => compare(class, linker, &mut code)?,
            Self::Spliterator => {
                let target = linker.call(
                    class,
                    &MethodRef {
                        class: Spliterators.name().into(),
                        name: "spliterator".into(),
                        descriptor: "(Ljava/util/Collection;I)Ljava/util/Spliterator;".into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(0), W::I32Const(0x10), W::Call(target)]);
                Vec::new()
            }
            Self::Each => unreachable!(),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn emit_create<R: Read + Seek>(
    modifiable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    wrap_view(0, W::I32Const(i32::from(modifiable)), linker, code);
}

fn wrap_view<R: Read + Seek>(
    base: u32,
    modifiable: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let marker = linker
        .classes
        .load_builtin(Builtin::Collections(RandomAccess));
    code.push(W::LocalGet(base));
    linker.type_test(marker, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    create_view(base, modifiable.clone(), true, linker, code);
    code.push(W::Else);
    create_view(base, modifiable, false, linker, code);
    code.push(W::End);
}

fn create_view<R: Read + Seek>(
    base: u32,
    modifiable: W<'static>,
    random: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(base));
    let kind = if random {
        ReversedRandomAccessList
    } else {
        ReversedList
    };
    code.extend([
        modifiable,
        W::StructNew(linker.builtin_instance(Builtin::Collections(kind))),
    ]);
}

fn check_modifiable<R: Read + Seek>(
    class: u32,
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, MODIFIABLE, receiver));
    reject_unmodifiable(linker, code);
}

fn reject_unmodifiable<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
    code.push(W::End);
}

fn size<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, BASE, 0));
    code.push(W::Call(call(linker, List, "size", "()I")?));
    Ok(())
}

fn indexed<R: Read + Seek>(
    class: u32,
    name: &'static str,
    descriptor: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let insertion = descriptor == ADD_AT;
    let has_value = descriptor != GET;
    let length = if has_value { 3 } else { 2 };
    size(class, linker, code)?;
    code.extend([W::LocalSet(length), W::LocalGet(1), W::LocalGet(length)]);
    code.push(W::Call(linker.list_helper(Helper::Bounds(insertion))));
    code.extend(get(class, BASE, 0));
    code.extend([W::LocalGet(length), W::LocalGet(1), W::I32Sub]);
    if !insertion {
        code.extend([W::I32Const(1), W::I32Sub]);
    }
    if has_value {
        code.push(W::LocalGet(2));
    }
    code.push(W::Call(call(linker, List, name, descriptor)?));
    Ok(vec![ValType::I32])
}

fn index<R: Read + Seek>(
    class: u32,
    last: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let opposite = if last { "indexOf" } else { "lastIndexOf" };
    code.extend(get(class, BASE, 0));
    code.extend([
        W::LocalGet(1),
        W::Call(call(linker, List, opposite, QUERY)?),
        W::LocalTee(2),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
    ]);
    size(class, linker, code)?;
    code.extend([W::LocalGet(2), W::I32Sub, W::I32Const(1), W::I32Sub, W::End]);
    Ok(vec![ValType::I32])
}

fn sub_list<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let check = linker.call(
        class,
        &MethodRef {
            class: "java/util/Objects".into(),
            name: "checkFromToIndex".into(),
            descriptor: "(III)I".into(),
        },
        false,
    )?;
    size(class, linker, code)?;
    code.extend([
        W::LocalSet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(check),
        W::Drop,
    ]);
    code.extend(get(class, BASE, 0));
    code.extend([
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32Sub,
        W::LocalGet(3),
        W::LocalGet(1),
        W::I32Sub,
        W::Call(call(linker, List, "subList", SUB_LIST)?),
    ]);
    code.push(W::LocalSet(4));
    code.extend(get(class, MODIFIABLE, 0));
    code.push(W::LocalSet(3));
    wrap_view(4, W::LocalGet(3), linker, code);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn compare<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, 0, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(2),
    ]);
    let comparable = linker.classes.load_builtin(Builtin::Sam(COMPARABLE));
    linker.checked_cast(comparable, 3, code);
    code.extend([
        W::LocalGet(1),
        W::Call(invoke(
            linker,
            COMPARABLE.name,
            COMPARABLE.method,
            COMPARABLE.descriptor,
            true,
        )?),
        W::Else,
    ]);
    code.extend(get(class, 0, 0));
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(invoke(
            linker,
            COMPARATOR.name,
            COMPARATOR.method,
            COMPARATOR.descriptor,
            true,
        )?),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

//! EnumSet serializes a proxy containing the enum class and selected constants.

use super::*;
use crate::wasm::bytecode::{Value, resource::serialization};

pub(in crate::wasm::bytecode) const PROXY: Builtin =
    Builtin::Serialization(serialization::Class::EnumSetProxy);
pub(in crate::wasm::bytecode) const ELEMENT_TYPE: u32 = 0;
pub(in crate::wasm::bytecode) const ELEMENTS: u32 = 1;
const ENUM_ARRAY: &str = "[Ljava/lang/Enum;";

pub(super) fn replace<R: Read + Seek>(
    layout: &Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (length, array, iterator, index) = (1, 2, 3, 4);
    let proxy = linker.builtin_instance(PROXY);
    let array_class = linker.classes.load(ENUM_ARRAY)?;
    let empty = linker.global(Value::Ref(array_class));
    let set_type = Builtin::Collections(Class::EnumSet);
    let iterator_type = Builtin::Collections(Class::Iterator);
    let get_iterator = virtual_call(set_type, "iterator", ITERATOR, linker)?;
    let next = virtual_call(iterator_type, "next", NEXT, linker)?;
    let component = virtual_call(
        Builtin::Class,
        "getComponentType",
        "()Ljava/lang/Class;",
        linker,
    )?;
    code.extend(list::get(layout.set, UNIVERSE, 0));
    code.extend([W::Call(linker.object_class_function()), W::Call(component)]);
    code.extend(list::get(layout.set, SIZE, 0));
    code.extend([
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::GlobalGet(empty),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array_class,
            array_size: 0,
        },
        W::GlobalSet(empty),
        W::End,
        W::GlobalGet(empty),
        W::Else,
        W::LocalGet(length),
        W::ArrayNewDefault(array_class),
        W::LocalSet(array),
        W::LocalGet(0),
        W::Call(get_iterator),
        W::LocalSet(iterator),
    ]);
    begin(index, length, code);
    code.extend([
        W::LocalGet(array),
        cast(layout.universe),
        W::LocalGet(index),
        W::LocalGet(iterator),
        W::Call(next),
        W::ArraySet(layout.universe),
    ]);
    end(index, code);
    code.extend([W::LocalGet(array), W::End, W::StructNew(proxy)]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (result, array, length, index) = (1, 2, 3, 4);
    let set_class = Class::EnumSet;
    let none = linker.call(
        class,
        &MethodRef {
            class: set_class.name().into(),
            name: "noneOf".into(),
            descriptor: BY_CLASS.into(),
        },
        false,
    )?;
    let add = virtual_call(Builtin::Collections(set_class), "add", ADD, linker)?;
    let enum_array = linker.classes.load(ENUM_ARRAY)?;
    let storage = linker
        .classes
        .reference_array()
        .expect("enum array storage");
    code.extend(list::get(class, ELEMENT_TYPE, 0));
    code.extend([W::Call(none), W::LocalSet(result)]);
    code.extend(list::get(class, ELEMENTS, 0));
    linker.checked_cast(enum_array, array, code);
    code.push(W::LocalSet(array));
    nonnull(array, linker, code);
    code.extend([
        W::LocalGet(array),
        cast(storage),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    begin(index, length, code);
    code.extend([
        W::LocalGet(result),
        W::LocalGet(array),
        cast(storage),
        W::LocalGet(index),
        W::ArrayGet(storage),
        W::Call(add),
        W::Drop,
    ]);
    end(index, code);
    code.push(W::LocalGet(result));
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

fn begin(index: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn end(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

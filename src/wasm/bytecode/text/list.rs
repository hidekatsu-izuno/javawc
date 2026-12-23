//! Direct ListFormat calls use the same adapter as MessageFormat list slots.
use super::*;
use crate::wasm::bytecode::collections::Class as Collection;

pub(super) fn factory<R: Read + Seek>(
    default: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = linker
        .classes
        .load_builtin(Builtin::Collections(Collection::Locale));
    let handle = if default {
        code.extend([
            W::Call(linker.format_locale()),
            W::LocalTee(0),
            cast(locale),
            W::I32Const(0),
            W::I32Const(0),
        ]);
        1
    } else {
        for local in 0..3 {
            nonnull(local, linker, code);
        }
        code.extend([W::LocalGet(0), cast(locale)]);
        read(linker.classes.load_builtin(ListType.builtin()), 1, 1, code);
        read(linker.classes.load_builtin(ListStyle.builtin()), 2, 1, code);
        3
    };
    code.extend([
        W::Call(linker.import(Import::ListCreate)),
        W::LocalSet(handle),
    ]);
    finish(handle, linker, code);
    Ok(if default {
        vec![PAYLOAD, EXTERN]
    } else {
        vec![EXTERN]
    })
}

pub(super) fn custom<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let root = linker.object_constant(Builtin::Collections(Collection::Locale), "ROOT");
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(super::super::arrays::ARRAY_HEAP),
        W::Call(linker.import(Import::ListCustom)),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([
        W::End,
        W::Call(linker.initialize(root.owner)),
        W::GlobalGet(root.index),
        W::LocalSet(0),
    ]);
    finish(1, linker, code);
    Ok(vec![EXTERN])
}

fn finish<R: Read + Seek>(handle: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(handle),
        W::LocalGet(0),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(MessageFormat.builtin())),
        W::LocalGet(handle),
        W::StructNew(linker.builtin_instance(ListFormat.builtin())),
    ]);
}

pub(super) fn patterns<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    for index in 0..5 {
        pattern(class, 0, index, linker, code)?;
    }
    code.push(W::ArrayNewFixed {
        array_type_index: strings,
        array_size: 5,
    });
    Ok(vec![])
}

pub(super) fn pattern<R: Read + Seek>(
    class: u32,
    local: u32,
    index: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    read(class, local, 1, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(index),
        W::Call(linker.import(Import::ListPattern)),
        cast(chars),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(())
}

pub(super) fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = virtual_call(ListFormat.builtin(), "getLocale", LOCALE, linker)?;
    let same = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let equal = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(locale),
        W::LocalGet(1),
        W::Call(locale),
        W::Call(same),
    ]);
    for index in 0..5 {
        pattern(class, 0, index, linker, code)?;
        pattern(class, 1, index, linker, code)?;
        code.extend([W::Call(equal), W::I32And]);
    }
    code.extend([W::Else, W::I32Const(0), W::End]);
    Ok(vec![])
}

pub(super) fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = virtual_call(ListFormat.builtin(), "getLocale", LOCALE, linker)?;
    let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
    let string_hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    // Objects.hash(locale, Arrays.hashCode(patterns))
    code.extend([
        W::LocalGet(0),
        W::Call(locale),
        W::Call(hash),
        W::I32Const(31),
        W::I32Add,
        W::I32Const(31),
        W::I32Mul,
        W::I32Const(1),
    ]);
    for index in 0..5 {
        code.extend([W::I32Const(31), W::I32Mul]);
        pattern(class, 0, index, linker, code)?;
        code.extend([W::Call(string_hash), W::I32Add]);
    }
    code.push(W::I32Add);
    Ok(vec![])
}

pub(super) fn iterator<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let list = Builtin::Collections(Collection::List);
    let ty = linker.classes.load_builtin(list);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().unwrap();
    let chars = linker.classes.load("[C")?;
    let message = linker.builtin_instance(MessageFormat.builtin());
    let init = constructor(
        class,
        MessageFormat.builtin(),
        message,
        "(Ljava/lang/String;Ljava/util/Locale;)V",
        linker,
    )?;
    code.push(W::LocalGet(1));
    linker.type_test(ty, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            list,
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(1),
        W::Else,
        W::LocalGet(1),
    ]);
    linker.type_test(objects, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([
        W::End,
        W::End,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([W::End, W::StructNewDefault(message), W::LocalTee(2)]);
    read(class, 0, 1, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::Call(linker.import(Import::MessageList)),
        cast(chars),
        W::StructNew(linker.runtime_string()),
        W::LocalGet(0),
        W::Call(virtual_call(
            ListFormat.builtin(),
            "getLocale",
            LOCALE,
            linker,
        )?),
        W::Call(init),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            MessageFormat.builtin(),
            "formatToCharacterIterator",
            attributed::FORMAT,
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD])
}

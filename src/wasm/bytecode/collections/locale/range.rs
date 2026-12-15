//! WasmGC representation of Locale.LanguageRange and its priority lists.
use super::*;
use crate::wasm::bytecode::documents::virtual_call;

pub(super) fn invalid<R: Read + Seek>(
    local: u32,
    chars: u32,
    string: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(local),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(local),
        code,
    );
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    weighted: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let result = if weighted { 3 } else { 2 };
    let weight = || {
        if weighted {
            W::LocalGet(2)
        } else {
            W::F64Const(1.0.into())
        }
    };
    code.extend(standard::text(1, string, chars));
    code.extend([
        weight(),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::LocaleRangeNew)),
        W::LocalSet(result + 1),
        W::LocalSet(result),
        W::LocalGet(result + 1),
        W::If(BlockType::Empty),
    ]);
    invalid(result, chars, string, linker, code);
    code.extend([
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(result),
        cast(chars),
        W::StructNew(string),
        super::super::list::set(class, 0),
        W::LocalGet(0),
        cast(class),
        weight(),
        super::super::list::set(class, 1),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let range = linker.builtin_instance(Builtin::Collections(LanguageRange));
    let list = linker.builtin_instance(Builtin::Collections(Class::ArrayList));
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::StructNewDefault(range),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::LocaleRangeParse)),
        W::LocalSet(2),
        W::LocalSet(1),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    invalid(2, chars, string, linker, code);
    // A mutable ArrayList owns the returned Object[] and may grow it.
    code.extend([
        W::End,
        W::I32Const(0),
        W::LocalGet(1),
        W::LocalGet(1),
        cast(objects),
        W::ArrayLen,
        W::StructNew(list),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    linker.type_test(class, code);
    code.extend([W::If(BlockType::Result(ValType::I32))]);
    code.extend(get(class, 0, 0));
    code.extend(get(class, 0, 1));
    code.push(W::Call(linker.string_equals()));
    code.extend(get(class, 1, 0));
    code.extend(get(class, 1, 1));
    code.extend([W::F64Eq, W::I32And]);
    // The older implementation compares the cached hashes even when only
    // one of the callers has invoked hashCode().
    if linker.classes.target_release() <= 11 {
        code.extend(get(class, 2, 0));
        code.extend(get(class, 2, 1));
        code.extend([W::I32Eq, W::I32And]);
    }
    code.extend([W::Else, W::I32Const(0), W::End]);
}

fn double_method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: "java/lang/Double".into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

pub(super) fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 2, 0));
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::I32Const(17 * 37),
    ]);
    code.extend(get(class, 0, 0));
    code.extend([
        W::Call(virtual_call(Builtin::String, "hashCode", "()I", linker)?),
        W::I32Add,
        W::I32Const(37),
        W::I32Mul,
    ]);
    code.extend(get(class, 1, 0));
    code.extend([
        W::Call(double_method(class, "hashCode", "(D)I", linker)?),
        W::I32Add,
        super::super::list::set(class, 2),
        W::End,
    ]);
    code.extend(get(class, 2, 0));
    Ok(())
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, 1, 0));
    code.extend([
        W::F64Const(1.0.into()),
        W::F64Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(class, 0, 0));
    code.push(W::Else);
    code.extend(get(class, 0, 0));
    code.push(W::Call(concat::word(";q=", linker)));
    code.extend(get(class, 1, 0));
    code.extend([
        W::Call(double_method(
            class,
            "toString",
            "(D)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(3)),
        W::End,
    ]);
    Ok(())
}

//! ISO code lists are cached in the guest so that callers share the strings
//! while receiving independent, writable arrays.
use super::*;
use crate::wasm::bytecode::{Value, documents::virtual_call};

fn codes<R: Read + Seek>(
    kind: W<'static>,
    strings: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        kind,
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(strings),
        W::StructNewDefault(linker.runtime_string()),
        W::Call(linker.import(Import::LocaleIsoCodes)),
        cast(strings),
    ]);
    Ok(())
}

pub(super) fn array<R: Read + Seek>(
    country: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let (key, kind) = if country {
        ("java/util/Locale/isoCountries", 0)
    } else {
        ("java/util/Locale/isoLanguages", 3)
    };
    let cache = linker.builtin_global(key, Value::Ref(strings));
    code.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
    codes(W::I32Const(kind), strings, linker, code)?;
    code.extend([
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
        cast(strings),
        W::ArrayLen,
        W::LocalTee(1),
        W::ArrayNewDefault(strings),
        W::LocalTee(0),
        cast(strings),
        W::I32Const(0),
        W::GlobalGet(cache),
        cast(strings),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArrayCopy {
            array_type_index_dst: strings,
            array_type_index_src: strings,
        },
        W::LocalGet(0),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn set<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let cache = linker.builtin_global("java/util/Locale/isoCountrySets", Value::Ref(objects));
    let factory = linker.call(
        class,
        &MethodRef {
            class: "java/util/Set".into(),
            name: "of".into(),
            descriptor: "([Ljava/lang/Object;)Ljava/util/Set;".into(),
        },
        true,
    )?;
    code.extend(get(linker.classes.load_builtin(Builtin::Enum), 1, 0));
    code.extend([
        W::LocalSet(1),
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(3),
        W::ArrayNewDefault(objects),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
        cast(objects),
        W::LocalGet(1),
        W::ArrayGet(objects),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    // PART1_ALPHA2 reuses the same String instances as getISOCountries().
    let alpha2 = linker.call(
        class,
        &MethodRef {
            class: "java/util/Locale".into(),
            name: "getISOCountries".into(),
            descriptor: "()[Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(alpha2),
        W::Else,
    ]);
    codes(W::LocalGet(1), strings, linker, code)?;
    code.push(W::End);
    code.extend([W::Call(factory), W::LocalSet(2)]);
    linker.publish_shared_object(2, code);
    code.extend([
        W::GlobalGet(cache),
        cast(objects),
        W::LocalGet(1),
        W::LocalGet(2),
        W::ArraySet(objects),
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn three<R: Read + Seek>(
    class: u32,
    country: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend(get(class, if country { 2 } else { 0 }, 0));
    code.push(W::LocalSet(1));
    code.extend(standard::text(1, string, chars));
    code.extend([W::ArrayLen, W::I32Eqz]);
    if !country {
        // Locale accepts three-letter language identifiers without validation.
        code.extend(standard::text(1, string, chars));
        code.extend([W::ArrayLen, W::I32Const(3), W::I32Eq, W::I32Or]);
    }
    code.extend([W::If(BlockType::Empty), W::LocalGet(1), W::Return, W::End]);
    code.extend(standard::text(1, string, chars));
    let (exception, init) = super::super::constructor(
        class,
        Builtin::MissingResourceException,
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        linker,
    )?;
    let (message, key) = if country {
        ("Couldn't find 3-letter country code for ", "ShortCountry")
    } else {
        ("Couldn't find 3-letter language code for ", "ShortLanguage")
    };
    code.extend([
        W::I32Const(i32::from(country)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::LocaleIsoThree)),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(exception),
        W::LocalTee(2),
        W::Call(concat::word(message, linker)),
        W::LocalGet(1),
        W::Call(linker.concatenate_strings(2)),
        W::Call(concat::word("FormatData_", linker)),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Object, "toString", STRING, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::Call(concat::word(key, linker)),
        W::Call(init),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        cast(chars),
        W::StructNew(string),
    ]);
    Ok(vec![PAYLOAD; 2])
}

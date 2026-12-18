//! A configured locale replaces the request preferences. A missing header
//! must not implicitly select the servlet container's default locale.
use super::{Class, emit::cast};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        arrays::ARRAY_HEAP,
        collections::Class as C,
        concat::word,
        documents::virtual_call,
        exceptions::{Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
        text::Class as T,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    numeric: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale = l.builtin_instance(Builtin::Collections(C::Locale));
    let chars = l.classes.load("[C")?;
    let request = Builtin::Servlet(Class::HttpRequest);
    let enumeration = Builtin::Collections(C::Enumeration);
    let (service, factory) = if numeric {
        (T::NumberFormatProvider, T::NumberFormat)
    } else {
        (T::DateFormatProvider, T::DateFormat)
    };
    let provider =
        l.classes.target_release() > 8 && l.classes.declares_service(Builtin::Text(service));
    c.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(word("Accept-Language", l)),
        W::Call(virtual_call(
            request,
            "getHeader",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Servlet(Class::Request),
            "getLocales",
            "()Ljava/util/Enumeration;",
            l,
        )?),
        W::LocalSet(2),
        W::End,
    ]);
    let array = l.classes.load("[Ljava/util/Locale;")?;
    if provider {
        c.extend([
            W::Call(l.import(Import::TextSpiEnabled)),
            W::If(BlockType::Empty),
            W::Call(static_call(
                class,
                Builtin::Text(factory),
                "getAvailableLocales",
                "()[Ljava/util/Locale;",
                l,
            )?),
            W::LocalSet(4),
            W::End,
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(enumeration, "hasMoreElements", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(2),
        W::Call(virtual_call(
            enumeration,
            "nextElement",
            "()Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(0),
        W::End,
        W::LocalGet(0),
        cast(locale),
        W::StructNewDefault(l.runtime_string()),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
    ]);
    if provider {
        c.extend([
            W::LocalGet(4),
            W::RefCastNullable(wasm_encoder::HeapType::Concrete(array)),
        ]);
    } else {
        c.push(W::RefNull(ARRAY_HEAP));
    }
    c.extend([
        W::I32Const(i32::from(l.classes.target_release())),
        W::Call(l.import(Import::JstlFormattingLocale)),
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD; if provider { 3 } else { 2 }])
}

// The tag library chooses its diagnostic bundle using the default locale,
// independently of the request locale used to parse dates and numbers.
// Arguments are the original value, tag, and invalid attribute name. A null
// value denotes a missing locale and a null attribute denotes a parse error.
pub(super) fn format_message<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let locale = Builtin::Collections(C::Locale);
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::Call(static_call(
            class,
            locale,
            "getDefault",
            "()Ljava/util/Locale;",
            l,
        )?),
        W::Call(virtual_call(
            locale,
            "getLanguage",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(word("ja", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for japanese in [true, false] {
        if !japanese {
            c.push(W::Else);
        }
        let (prefix, missing, invalid, suffix, parse, number) = if japanese {
            (
                "&lt;",
                "&gt; 内で、解析されたロケールを確定できません",
                "&gt; で、無効な ",
                " 属性です: \"",
                "&gt; 内にある、value 属性を解析できません: \"",
                "&gt; 内にある、value 属性を java.lang.Number 型で解析できません: \"",
            )
        } else {
            (
                "In &lt;",
                "&gt;, a parse locale can not be established",
                "&gt;, invalid ",
                " attribute: \"",
                "&gt;, value attribute can not be parsed: \"",
                "&gt;, value attribute can not be parsed into java.lang.Number: \"",
            )
        };
        c.extend([
            W::Call(word(prefix, l)),
            W::LocalGet(1),
            W::Call(concat),
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(missing, l)),
            W::Else,
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::Call(word("formatNumber", l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(number, l)),
            W::Else,
            W::Call(word(parse, l)),
            W::End,
            W::Else,
            W::Call(word(invalid, l)),
            W::LocalGet(2),
            W::Call(concat),
            W::Call(word(suffix, l)),
            W::Call(concat),
            W::End,
            W::LocalGet(0),
            W::Call(concat),
            W::Call(word("\"", l)),
            W::Call(concat),
            W::End,
            W::Call(concat),
        ]);
    }
    c.push(W::End);
    Ok(())
}

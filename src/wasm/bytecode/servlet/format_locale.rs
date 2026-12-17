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

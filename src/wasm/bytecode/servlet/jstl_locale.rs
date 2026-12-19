//! JSTL LocaleSupport resolves resource bundles in the current deployment.
use super::{Class, Class::*, Op};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections::{self, Class as C},
        concat::word,
        documents::virtual_call,
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
        text,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const FULL: &str = "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;[Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;";
const CONFIG: Builtin = Builtin::Servlet(JstlConfig);
const PAGE: Builtin = Builtin::Servlet(PageContext);
const CONTEXT: Builtin = Builtin::Servlet(LocalizationContext);
const LOCALE: Builtin = Builtin::Collections(C::Locale);
const BUNDLE: Builtin = Builtin::Collections(C::ResourceBundle);
const FIND: &str = "(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;)Ljava/lang/Object;";
const STR: &str = "()Ljava/lang/String;";
const NIL: W<'static> = W::RefNull(NULL_REF);
runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlLocaleSupport,"<init>","()V") => Op::Noop,
    (JstlLocaleSupport,"getLocalizedMessage","(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;)Ljava/lang/String;") => Op::JstlLocale,
    (JstlLocaleSupport,"getLocalizedMessage","(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Op::JstlLocale,
    (JstlLocaleSupport,"getLocalizedMessage","(Ljakarta/servlet/jsp/PageContext;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;") => Op::JstlLocale,
    (JstlLocaleSupport,"getLocalizedMessage",FULL) => Op::JstlLocale,
}

const B: u32 = 4; // resource bundle
const L: u32 = 5; // preferred locale
const TMP: u32 = 6;
const PREFS: u32 = 7;
const MESSAGE: u32 = 8;
const ERR: u32 = 9;
pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let desc = method.descriptor.as_str();
    if desc != FULL {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            if desc.contains("[Ljava/lang/Object;") {
                W::LocalGet(2)
            } else {
                NIL
            },
            if desc.contains("String;Ljava/lang/String;") {
                W::LocalGet(2)
            } else {
                NIL
            },
            W::Call(static_call(
                class,
                Builtin::Servlet(JstlLocaleSupport),
                "getLocalizedMessage",
                FULL,
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    let find = static_call(class, CONFIG, "find", FIND, l)?;
    // A supplied LocalizationContext already identifies the desired bundle.
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(word("jakarta.servlet.jsp.jstl.fmt.localizationContext", l)),
        W::Call(find),
        W::LocalTee(3),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(3),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CONTEXT))),
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Call(virtual_call(
            CONTEXT,
            "getResourceBundle",
            "()Ljava/util/ResourceBundle;",
            l,
        )?),
        W::LocalSet(B),
        W::LocalGet(3),
        W::Call(virtual_call(
            CONTEXT,
            "getLocale",
            "()Ljava/util/Locale;",
            l,
        )?),
        W::LocalSet(L),
        W::Br(2),
        W::End,
        W::LocalGet(3),
    ]);
    let string = l.runtime_string();
    l.checked_cast(string, TMP, c);
    c.extend([
        W::Drop,
        W::End,
        W::LocalGet(3),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::BrIf(0),
    ]);
    lookup(class, find, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(B),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    let fmt = Builtin::Text(text::Class::MessageFormat);
    let (ty, init) =
        collections::constructor(class, fmt, "(Ljava/lang/String;Ljava/util/Locale;)V", l)?;
    c.extend([
        W::LocalGet(B),
        W::LocalGet(1),
        W::Call(virtual_call(
            BUNDLE,
            "getString",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(MESSAGE),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(TMP),
        W::LocalGet(MESSAGE),
        W::LocalGet(L),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(static_call(
            class,
            LOCALE,
            "getDefault",
            "()Ljava/util/Locale;",
            l,
        )?),
        W::Else,
        W::LocalGet(L),
        W::End,
        W::Call(init),
        W::LocalGet(TMP),
        W::LocalGet(2),
        W::Call(virtual_call(
            fmt,
            "format",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(MESSAGE),
        W::End,
        W::LocalGet(MESSAGE),
        W::Return,
    ]);
    catch_missing(l, c);
    c.extend([
        W::End,
        W::Call(word("???", l)),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(word("???", l)),
        W::Call(l.concatenate_strings(3)),
    ]);
    Ok(vec![PAYLOAD; 6])
}

fn catch_missing<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(ERR),
        W::RefTestNonNull(HeapType::Concrete(
            l.builtin_instance(Builtin::MissingResourceException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERR),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}

fn lookup<R: Read + Seek>(
    class: u32,
    find: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let enumeration = Builtin::Collections(C::Enumeration);
    c.push(W::Block(BlockType::Empty));
    configured(class, find, "jakarta.servlet.jsp.jstl.fmt.locale", l, c)?;
    c.extend([
        W::LocalGet(L),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            PAGE,
            "getRequest",
            "()Ljakarta/servlet/ServletRequest;",
            l,
        )?),
        W::LocalTee(TMP),
        W::Call(word("accept-language", l)),
        W::Call(virtual_call(
            Builtin::Servlet(HttpRequest),
            "getHeader",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::Servlet(Request),
            "getLocales",
            "()Ljava/util/Enumeration;",
            l,
        )?),
        W::LocalSet(PREFS),
        W::Loop(BlockType::Empty),
        W::LocalGet(PREFS),
        W::Call(virtual_call(enumeration, "hasMoreElements", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PREFS),
        W::Call(virtual_call(
            enumeration,
            "nextElement",
            "()Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(L),
    ]);
    candidate(class, 3, l, c)?;
    c.extend([W::Br(0), W::End, W::End, W::Else]);
    candidate(class, 1, l, c)?;
    c.push(W::End);
    configured(
        class,
        find,
        "jakarta.servlet.jsp.jstl.fmt.fallbackLocale",
        l,
        c,
    )?;
    c.extend([
        W::LocalGet(L),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    candidate(class, 1, l, c)?;
    c.push(W::End);
    // A root bundle has no preferred response locale.
    c.extend([NIL, W::LocalSet(B), NIL, W::LocalSet(L)]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(3),
        W::Call(word("", l)),
        W::Call(static_call(
            class,
            LOCALE,
            "forLanguageTag",
            "(Ljava/lang/String;)Ljava/util/Locale;",
            l,
        )?),
        W::Call(load(class, l)?),
        W::LocalSet(B),
        W::Br(3),
    ]);
    catch_missing(l, c);
    c.extend([
        W::Br(1),
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(
            PAGE,
            "getResponse",
            "()Ljakarta/servlet/ServletResponse;",
            l,
        )?),
        W::LocalTee(TMP),
        W::LocalGet(L),
        W::Call(virtual_call(
            Builtin::Servlet(Response),
            "setLocale",
            "(Ljava/util/Locale;)V",
            l,
        )?),
        W::LocalGet(0),
        W::Call(virtual_call(
            PAGE,
            "getSession",
            "()Ljakarta/servlet/http/HttpSession;",
            l,
        )?),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(word("jakarta.servlet.jsp.jstl.fmt.request.charset", l)),
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::Servlet(Response),
            "getCharacterEncoding",
            STR,
            l,
        )?),
        W::I32Const(3),
        W::Call(virtual_call(
            Builtin::Servlet(JspContext),
            "setAttribute",
            "(Ljava/lang/String;Ljava/lang/Object;I)V",
            l,
        )?),
        W::End,
    ]);
    Ok(())
}

fn configured<R: Read + Seek>(
    class: u32,
    find: u32,
    key: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(word(key, l)),
        W::Call(find),
        W::LocalTee(L),
        W::RefIsNull,
        W::LocalGet(L),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(LOCALE))),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(L),
    ]);
    let string = l.runtime_string();
    l.checked_cast(string, TMP, c);
    c.extend([
        W::I32Const(95),
        W::I32Const(45),
        W::Call(virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            l,
        )?),
        W::Call(static_call(
            class,
            LOCALE,
            "forLanguageTag",
            "(Ljava/lang/String;)Ljava/util/Locale;",
            l,
        )?),
        W::LocalSet(L),
        W::End,
    ]);
    Ok(())
}

fn load<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        BUNDLE,
        "getBundle",
        "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/ResourceBundle;",
        l,
    )
}

// getBundle may fall back to an unrelated default locale. JSTL only accepts
// the requested language with either no country or the requested country.
fn candidate<R: Read + Seek>(
    class: u32,
    depth: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let language = virtual_call(LOCALE, "getLanguage", STR, l)?;
    let country = virtual_call(LOCALE, "getCountry", STR, l)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(3),
        W::LocalGet(L),
        W::Call(load(class, l)?),
        W::LocalTee(B),
        W::Call(virtual_call(
            BUNDLE,
            "getLocale",
            "()Ljava/util/Locale;",
            l,
        )?),
        W::LocalTee(TMP),
        W::Call(language),
        W::LocalGet(L),
        W::Call(language),
        W::Call(equals),
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(TMP),
        W::Call(country),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::BrIf(depth + 3),
        W::LocalGet(TMP),
        W::Call(country),
        W::LocalGet(L),
        W::Call(country),
        W::Call(equals),
        W::BrIf(depth + 3),
        W::Br(2),
    ]);
    catch_missing(l, c);
    c.push(W::End);
    Ok(())
}

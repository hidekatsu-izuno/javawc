//! JSTL TLVs stream the XML view supplied by PageData through the same
//! StAX cursor used by application code. Both validators consume start tags.
use super::{
    Class,
    Class::*,
    Op,
    emit::{cast, get, set},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections::{self, Class as C},
        concat::word,
        documents::{Class as D, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

pub(super) const READER: Builtin = Builtin::Document(D::XmlStreamReader);
const FACTORY: Builtin = Builtin::Document(D::XmlInputFactory);
const SET: Builtin = Builtin::Collections(C::HashSet);
const TOKENS: Builtin = Builtin::Collections(C::StringTokenizer);
const STRING: &str = "()Ljava/lang/String;";
const INDEXED: &str = "(I)Ljava/lang/String;";
const TEST: &str = "(Ljava/lang/Object;)Z";
const FAILED: u32 = 1; // field 0 contains the superclass init parameters

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlPermitted, "<init>", "()V") => Op::Noop,
    (JstlPermitted, "release", "()V") => Op::JstlPermitted,
    (JstlPermitted, "validate", "(Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/PageData;)[Ljakarta/servlet/jsp/tagext/ValidationMessage;") => Op::JstlPermitted,
}

// Convert a string on the stack to the one-element array required by JSTL.
pub(super) fn message<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        Builtin::Servlet(ValidationMessage),
        "(Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::LocalSet(5),
        W::StructNewDefault(ty),
        W::LocalTee(6),
        W::RefNull(NULL_REF),
        W::LocalGet(5),
        W::Call(init),
        W::LocalGet(6),
        W::ArrayNewFixed {
            array_type_index: l
                .classes
                .load("[Ljakarta/servlet/jsp/tagext/ValidationMessage;")?,
            array_size: 1,
        },
        W::Return,
    ]);
    Ok(())
}

// Locals 4..7 are references reserved by both validate implementations.
// The callback may branch to the loop to skip a start tag.
pub(super) fn scan<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    start: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    nonnull(3, l, c);
    let close = virtual_call(READER, "close", "()V", l)?;
    let close_input = virtual_call(Builtin::InputStream, "close", "()V", l)?;
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Servlet(PageData),
            "getInputStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        W::LocalSet(7),
        W::Call(static_call(
            class,
            FACTORY,
            "newFactory",
            "()Ljavax/xml/stream/XMLInputFactory;",
            l,
        )?),
        W::LocalGet(7),
        W::Call(virtual_call(
            FACTORY,
            "createXMLStreamReader",
            "(Ljava/io/InputStream;)Ljavax/xml/stream/XMLStreamReader;",
            l,
        )?),
        W::LocalSet(4),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::Call(virtual_call(READER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(4),
        W::Call(virtual_call(READER, "next", "()I", l)?),
        W::I32Const(1),
        W::I32Ne,
        W::BrIf(0),
    ]);
    start(l, c)?;
    c.extend([W::Br(0), W::End, W::End, W::RefNull(NULL_REF), W::Br(1)]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(5));
    for (local, method) in [(4, close), (7, close_input)] {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(local),
            W::Call(method),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(5),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for error in [Builtin::Document(D::XmlStreamError), Builtin::IOException] {
        c.extend([
            W::LocalGet(5),
            W::RefTestNonNull(HeapType::Concrete(l.exception(error))),
            W::If(BlockType::Empty),
            W::LocalGet(5),
            W::Call(l.object_to_string()?),
        ]);
        message(class, l, c)?;
        c.push(W::End);
    }
    c.extend([W::LocalGet(5), W::Throw(exceptions::TAG), W::End]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if method.name == "release" {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::I32Const(0),
            set(class, FAILED),
        ]);
        return Ok(vec![]);
    }
    const ALLOWED: u32 = 8;
    const TOKENIZER: u32 = 9;
    const VALUE: u32 = 10;
    const INDEX: u32 = 11;
    let (set_ty, set_init) = collections::constructor(class, SET, "()V", l)?;
    let (tokens, init) = collections::constructor(class, TOKENS, "(Ljava/lang/String;)V", l)?;
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Servlet(TagLibraryValidator),
            "getInitParameters",
            "()Ljava/util/Map;",
            l,
        )?),
        W::LocalSet(VALUE),
    ]);
    nonnull(VALUE, l, c);
    c.extend([
        W::LocalGet(VALUE),
        W::Call(word("permittedTaglibs", l)),
        W::Call(virtual_call(
            Builtin::Collections(C::Map),
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
    ]);
    let string = l.runtime_string();
    l.checked_cast(string, VALUE, c);
    c.push(W::LocalSet(VALUE));
    nonnull(VALUE, l, c);
    c.extend([
        W::StructNewDefault(set_ty),
        W::LocalTee(ALLOWED),
        W::Call(set_init),
        W::StructNewDefault(tokens),
        W::LocalTee(TOKENIZER),
        W::LocalGet(VALUE),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TOKENIZER),
        W::Call(virtual_call(TOKENS, "hasMoreTokens", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ALLOWED),
        W::LocalGet(TOKENIZER),
        W::Call(virtual_call(TOKENS, "nextToken", STRING, l)?),
        W::Call(virtual_call(SET, "add", TEST, l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    let equals = virtual_call(Builtin::String, "equals", TEST, l)?;
    scan(class, l, c, |l, c| {
        // JSTL uses a non-namespace-aware SAX parser, so the qualified
        // element name is jsp:root and xmlns:jsp is always exempt.
        for (method, text) in [("getLocalName", "root"), ("getPrefix", "jsp")] {
            c.extend([
                W::Call(word(text, l)),
                W::LocalGet(4),
                W::Call(virtual_call(READER, method, STRING, l)?),
                W::Call(equals),
                W::I32Eqz,
                W::BrIf(0),
            ]);
        }
        c.extend([
            W::I32Const(0),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(4),
            W::Call(virtual_call(READER, "getNamespaceCount", "()I", l)?),
            W::I32GeU,
            W::BrIf(1),
            W::Block(BlockType::Empty),
            W::LocalGet(4),
            W::LocalGet(INDEX),
            W::Call(virtual_call(READER, "getNamespacePrefix", INDEXED, l)?),
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::BrIf(0),
            W::Call(word("jsp", l)),
            W::LocalGet(VALUE),
            W::Call(equals),
            W::BrIf(0),
            W::Call(word("", l)),
            W::LocalGet(VALUE),
            W::Call(equals),
            W::BrIf(0),
            W::LocalGet(4),
            W::LocalGet(INDEX),
            W::Call(virtual_call(READER, "getNamespaceURI", INDEXED, l)?),
            W::LocalTee(VALUE),
            W::LocalGet(2),
            W::Call(equals),
            W::BrIf(0),
            W::LocalGet(ALLOWED),
            W::LocalGet(VALUE),
            W::Call(virtual_call(SET, "contains", TEST, l)?),
            W::BrIf(0),
            W::LocalGet(0),
            cast(class),
            W::I32Const(1),
            set(class, FAILED),
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(())
    })?;
    let stringify = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.extend(get(class, FAILED, 0));
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word("taglib ", l)),
        W::LocalGet(1),
        W::Call(stringify),
        W::Call(word(" (", l)),
        W::LocalGet(2),
        W::Call(stringify),
        W::Call(word(
            ") allows only the following taglibs to be imported: ",
            l,
        )),
        W::LocalGet(ALLOWED),
        W::Call(stringify),
        W::Call(l.concatenate_strings(6)),
    ]);
    message(class, l, c)?;
    c.extend([W::End, W::RefNull(NULL_REF)]);
    let mut locals = vec![PAYLOAD; 7];
    locals.push(ValType::I32);
    Ok(locals)
}

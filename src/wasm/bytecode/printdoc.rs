//! Document representations and headless byte/character access.
mod data;
use super::{
    Body, collections,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    standard,
};
use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC},
    wasm::archive_runtime::Import,
};
use Builtin::PrintDoc as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const E: BlockType = BlockType::Empty;
const GET: &str = "()Ljava/lang/String;";
const INIT: &str = "(Ljava/lang/String;)V";
const NULL: W<'static> = W::RefNull(NULL_REF);
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Doc,
    SimpleDoc,
    DocFlavor,
    ServiceFormatted,
    Reader,
    String,
    CharArray,
    Url,
    InputStream,
    ByteArray,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Doc,
        SimpleDoc,
        DocFlavor,
        ServiceFormatted,
        Reader,
        String,
        CharArray,
        Url,
        InputStream,
        ByteArray,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Doc => "javax/print/Doc",
            SimpleDoc => "javax/print/SimpleDoc",
            DocFlavor => "javax/print/DocFlavor",
            ServiceFormatted => "javax/print/DocFlavor$SERVICE_FORMATTED",
            Reader => "javax/print/DocFlavor$READER",
            String => "javax/print/DocFlavor$STRING",
            CharArray => "javax/print/DocFlavor$CHAR_ARRAY",
            Url => "javax/print/DocFlavor$URL",
            InputStream => "javax/print/DocFlavor$INPUT_STREAM",
            ByteArray => "javax/print/DocFlavor$BYTE_ARRAY",
        }
    }
    fn representation(self) -> &'static str {
        match self {
            Reader => "java.io.Reader",
            String => "java.lang.String",
            CharArray => "[C",
            Url => "java.net.URL",
            InputStream => "java.io.InputStream",
            ByteArray => "[B",
            _ => unreachable!(),
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Doc => PUBLIC | INTERFACE | ABSTRACT,
            DocFlavor => PUBLIC,
            SimpleDoc => PUBLIC | FINAL,
            _ => PUBLIC | STATIC,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            SimpleDoc => vec![B(Doc)],
            DocFlavor => vec![Builtin::Serializable, Builtin::Cloneable],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            DocFlavor => &[PAYLOAD; 3],
            SimpleDoc => &[PAYLOAD; 5],
            _ => &[],
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Doc | SimpleDoc | DocFlavor => Builtin::Object,
            _ => B(DocFlavor),
        }
    }
}
pub(super) fn object_constants(k: Class) -> Option<&'static [&'static str]> {
    match k {
        Url | InputStream | ByteArray => Some(&[
            "TEXT_PLAIN_HOST",
            "TEXT_PLAIN_UTF_8",
            "TEXT_PLAIN_UTF_16",
            "TEXT_PLAIN_UTF_16BE",
            "TEXT_PLAIN_UTF_16LE",
            "TEXT_PLAIN_US_ASCII",
            "TEXT_HTML_HOST",
            "TEXT_HTML_UTF_8",
            "TEXT_HTML_UTF_16",
            "TEXT_HTML_UTF_16BE",
            "TEXT_HTML_UTF_16LE",
            "TEXT_HTML_US_ASCII",
            "PDF",
            "POSTSCRIPT",
            "PCL",
            "GIF",
            "JPEG",
            "PNG",
            "AUTOSENSE",
        ]),
        Reader | String | CharArray => Some(&["TEXT_PLAIN", "TEXT_HTML"]),
        ServiceFormatted => Some(&["RENDERABLE_IMAGE", "PRINTABLE", "PAGEABLE"]),
        _ => None,
    }
}
pub(super) fn emit_constant<T: Read + Seek>(
    k: Class,
    name: &str,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (mime, rep) = match (k, name) {
        (Url | InputStream | ByteArray, "TEXT_PLAIN_HOST") => {
            ("text/plain; charset=\"utf-8\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_PLAIN_UTF_8") => {
            ("text/plain; charset=\"utf-8\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_PLAIN_UTF_16") => {
            ("text/plain; charset=\"utf-16\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_PLAIN_UTF_16BE") => {
            ("text/plain; charset=\"utf-16be\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_PLAIN_UTF_16LE") => {
            ("text/plain; charset=\"utf-16le\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_PLAIN_US_ASCII") => {
            ("text/plain; charset=\"us-ascii\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_HOST") => {
            ("text/html; charset=\"utf-8\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_UTF_8") => {
            ("text/html; charset=\"utf-8\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_UTF_16") => {
            ("text/html; charset=\"utf-16\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_UTF_16BE") => {
            ("text/html; charset=\"utf-16be\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_UTF_16LE") => {
            ("text/html; charset=\"utf-16le\"", k.representation())
        }
        (Url | InputStream | ByteArray, "TEXT_HTML_US_ASCII") => {
            ("text/html; charset=\"us-ascii\"", k.representation())
        }
        (Url | InputStream | ByteArray, "PDF") => ("application/pdf", k.representation()),
        (Url | InputStream | ByteArray, "POSTSCRIPT") => {
            ("application/postscript", k.representation())
        }
        (Url | InputStream | ByteArray, "PCL") => ("application/vnd.hp-pcl", k.representation()),
        (Url | InputStream | ByteArray, "GIF") => ("image/gif", k.representation()),
        (Url | InputStream | ByteArray, "JPEG") => ("image/jpeg", k.representation()),
        (Url | InputStream | ByteArray, "PNG") => ("image/png", k.representation()),
        (Url | InputStream | ByteArray, "AUTOSENSE") => {
            ("application/octet-stream", k.representation())
        }
        (Reader | String | CharArray, "TEXT_PLAIN") => {
            ("text/plain; charset=\"utf-16\"", k.representation())
        }
        (Reader | String | CharArray, "TEXT_HTML") => {
            ("text/html; charset=\"utf-16\"", k.representation())
        }
        (ServiceFormatted, "RENDERABLE_IMAGE") => (
            "application/x-java-jvm-local-objectref",
            "java.awt.image.renderable.RenderableImage",
        ),
        (ServiceFormatted, "PRINTABLE") => (
            "application/x-java-jvm-local-objectref",
            "java.awt.print.Printable",
        ),
        (ServiceFormatted, "PAGEABLE") => (
            "application/x-java-jvm-local-objectref",
            "java.awt.print.Pageable",
        ),
        _ => unreachable!(),
    };
    c.extend([
        W::Call(word(mime, l)),
        W::Call(word(rep, l)),
        W::Call(word(&format!("{mime}; class=\"{rep}\""), l)),
        W::StructNew(l.builtin_instance(B(k))),
    ]);
    Ok(())
}
pub(super) fn method_exceptions(owner: &str, n: &str, _: &str) -> &'static [&'static str] {
    if matches!(owner, "javax/print/Doc" | "javax/print/SimpleDoc")
        && matches!(n, "getPrintData" | "getStreamForBytes" | "getReaderForText")
    {
        &["java/io/IOException"]
    } else {
        &[]
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(k: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        const DOC: &[(&str, &str)] = &[
            (
                "<init>",
                "(Ljava/lang/Object;Ljavax/print/DocFlavor;Ljavax/print/attribute/DocAttributeSet;)V",
            ),
            ("getDocFlavor", "()Ljavax/print/DocFlavor;"),
            ("getPrintData", "()Ljava/lang/Object;"),
            ("getAttributes", "()Ljavax/print/attribute/DocAttributeSet;"),
            ("getReaderForText", "()Ljava/io/Reader;"),
            ("getStreamForBytes", "()Ljava/io/InputStream;"),
        ];
        let api: &'static [(&str, &str)] = match k {
            Doc => &DOC[1..],
            SimpleDoc => DOC,
            DocFlavor => &[
                ("<init>", "(Ljava/lang/String;Ljava/lang/String;)V"),
                ("getMediaType", GET),
                ("getMediaSubtype", GET),
                ("getMimeType", GET),
                ("getRepresentationClassName", GET),
                ("getParameter", "(Ljava/lang/String;)Ljava/lang/String;"),
                ("hashCode", "()I"),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("toString", GET),
            ],
            _ => &[("<init>", INIT)],
        };
        api.iter().copied()
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(k)
            .find(|&(a, b)| (a, b) == (n, d))
            .map(|(a, b)| Self(k, a, b))
    }
    pub(super) fn access(self) -> u16 {
        if self.0 == Doc {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<T>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(k, n, _d) = self;
        let mut locals = vec![];
        match (k, n) {
            (Doc, _) => c.push(W::Unreachable),
            (SimpleDoc, _) => locals = data::emit(class, n, l, c)?,
            (_, "<init>") => {
                nonnull(1, l, c);
                let raw = if k == DocFlavor {
                    nonnull(2, l, c);
                    2
                } else {
                    1
                };
                let rep = match k {
                    DocFlavor => W::LocalGet(2),
                    ServiceFormatted => W::LocalGet(1),
                    _ => W::Call(word(k.representation(), l)),
                };
                if k == ServiceFormatted {
                    c.push(W::Call(word("application/x-java-jvm-local-objectref", l)))
                } else {
                    c.push(W::LocalGet(1))
                }
                let tmp = raw + 1;
                text(0, tmp, l, c)?;
                c.extend([W::LocalTee(tmp), W::RefIsNull, W::If(E)]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(W::End);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(tmp),
                    put(class, 0),
                    W::LocalGet(0),
                    cast(class),
                    rep.clone(),
                    put(class, 1),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(tmp),
                    W::Call(word("; class=\"", l)),
                    rep,
                    W::Call(word("\"", l)),
                    W::Call(l.concatenate_strings(4)),
                    put(class, 2),
                ]);
                locals.push(PAYLOAD)
            }
            (_, "getMimeType") => field(class, 0, 0, c),
            (_, "getRepresentationClassName") => field(class, 1, 0, c),
            (_, "toString") => field(class, 2, 0, c),
            (_, "hashCode") => {
                field(class, 2, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    l,
                )?))
            }
            (_, "equals") => {
                c.push(W::LocalGet(1));
                l.type_test(class, c);
                c.push(W::If(BlockType::Result(ValType::I32)));
                field(class, 2, 0, c);
                field(class, 2, 1, c);
                c.extend([W::Call(l.string_equals()), W::Else, W::I32Const(0), W::End]);
            }
            _ => {
                field(class, 0, 0, c);
                let op = match n {
                    "getMediaType" => 1,
                    "getMediaSubtype" => 2,
                    _ => 3,
                };
                text(op, if op == 3 { 2 } else { 1 }, l, c)?;
                locals.push(PAYLOAD)
            }
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn put(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
fn text<T: Read + Seek>(
    op: i32,
    tmp: u32,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    c.extend(standard::backing(string, chars));
    if op == 3 {
        nonnull(1, l, c);
        c.push(W::LocalGet(1))
    } else {
        c.push(W::Call(word("", l)))
    }
    c.extend(standard::backing(string, chars));
    c.extend([
        W::I32Const(op),
        W::Call(l.import(Import::DocFlavorText)),
        W::LocalTee(tmp),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::LocalGet(tmp),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(())
}

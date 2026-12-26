//! Match the text emitted by the JDK event objects. A start event's qualified
//! name includes its namespace URI, unlike the XMLStreamWriter wire format.
use super::*;
use crate::wasm::bytecode::writers;

pub(super) const WRITE: &str = "(Ljava/io/Writer;)V";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TEMP: u32 = 2;
    const INDEX: u32 = 3;
    let write = virtual_call(
        Builtin::Writer(writers::Class::Writer),
        "write",
        "(Ljava/lang/String;)V",
        linker,
    )?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let qname = Builtin::Document(XmlQualifiedName);
    let prefix = virtual_call(qname, "getPrefix", STRING, linker)?;
    let uri = virtual_call(qname, "getNamespaceURI", STRING, linker)?;
    let local = virtual_call(qname, "getLocalPart", STRING, linker)?;
    let replace = virtual_call(
        Builtin::String,
        "replace",
        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        linker,
    )?;
    macro_rules! literal {
        ($text:expr) => {
            code.extend([
                W::LocalGet(1),
                W::Call(concat::word($text, linker)),
                W::Call(write),
            ])
        };
    }
    macro_rules! value {
        ($slot:expr) => { value!($slot, false) };
        ($slot:expr, $attribute:expr) => {{
            code.push(W::LocalGet(1));
            field(class, $slot, 0, code);
            code.extend([
                W::LocalTee(TEMP),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(concat::word("null", linker)),
                W::Else,
                W::LocalGet(TEMP),
            ]);
            if $attribute {
                escaped(true, replace, linker, code);
            }
            code.extend([W::End, W::Call(write)]);
        }};
    }
    exceptions::open_catch(code);
    for kind in [
        abi::START_DOCUMENT,
        abi::START_ELEMENT,
        abi::END_ELEMENT,
        abi::CHARACTERS,
        abi::COMMENT,
        abi::PROCESSING_INSTRUCTION,
        9,
        10,
        11,
        13,
    ] {
        field(class, KIND, 0, code);
        code.extend([W::I32Const(kind), W::I32Eq, W::If(BlockType::Empty)]);
        match kind {
            abi::START_DOCUMENT => {
                literal!("<?xml version=\"");
                value!(TEXT);
                literal!("\" encoding='");
                value!(EXTRA);
                literal!("'");
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(4), W::I32And, W::If(BlockType::Empty)]);
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(2), W::I32And, W::If(BlockType::Empty)]);
                literal!(" standalone='yes'");
                code.push(W::Else);
                literal!(" standalone='no'");
                code.extend([W::End, W::End]);
                literal!("?>");
            }
            9 => {
                literal!("&");
                value!(TEXT);
                literal!(";");
            }
            11 => {
                value!(TEXT);
            }
            abi::CHARACTERS => {
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(2), W::I32And, W::If(BlockType::Empty)]);
                literal!("<![CDATA[");
                value!(TEXT);
                literal!("]]>");
                code.push(W::Else);
                code.push(W::LocalGet(1));
                field(class, TEXT, 0, code);
                escaped(false, replace, linker, code);
                code.extend([W::Call(write), W::End]);
            }
            abi::COMMENT => {
                literal!("<!--");
                value!(TEXT);
                literal!("-->");
            }
            abi::PROCESSING_INSTRUCTION => {
                literal!("<?");
                value!(EXTRA);
                field(class, TEXT, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                literal!(" ");
                value!(TEXT);
                code.push(W::End);
                literal!("?>");
            }
            _ => {
                if kind == abi::START_ELEMENT {
                    literal!("<");
                    field(class, NAME, 0, code);
                    code.extend([
                        W::Call(uri),
                        W::LocalTee(TEMP),
                        W::Call(length),
                        W::If(BlockType::Empty),
                    ]);
                    literal!("['");
                    code.extend([W::LocalGet(1), W::LocalGet(TEMP), W::Call(write)]);
                    literal!("']:");
                    code.push(W::LocalGet(1));
                    field(class, NAME, 0, code);
                    code.extend([W::Call(prefix), W::Call(write)]);
                    literal!(":");
                    code.push(W::End);
                } else {
                    if kind == abi::END_ELEMENT {
                        literal!("</");
                    }
                    field(class, NAME, 0, code);
                    code.extend([
                        W::Call(prefix),
                        W::LocalTee(TEMP),
                        W::Call(length),
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::LocalGet(TEMP),
                        W::Call(write),
                    ]);
                    literal!(":");
                    code.push(W::End);
                }
                code.push(W::LocalGet(1));
                field(class, NAME, 0, code);
                code.extend([W::Call(local), W::Call(write)]);
                if kind == abi::START_ELEMENT {
                    for slot in [ATTRS, NAMESPACES] {
                        field(class, slot, 0, code);
                        code.extend([
                            W::LocalSet(TEMP),
                            W::I32Const(0),
                            W::LocalSet(INDEX),
                            W::Block(BlockType::Empty),
                            W::Loop(BlockType::Empty),
                            W::LocalGet(INDEX),
                            W::LocalGet(TEMP),
                            W::Call(virtual_call(LIST, "size", "()I", linker)?),
                            W::I32GeU,
                            W::BrIf(1),
                        ]);
                        literal!(" ");
                        code.extend([
                            W::LocalGet(TEMP),
                            W::LocalGet(INDEX),
                            W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?),
                            W::LocalGet(1),
                            W::Call(virtual_call(EVENT, "writeAsEncodedUnicode", WRITE, linker)?),
                            W::LocalGet(INDEX),
                            W::I32Const(1),
                            W::I32Add,
                            W::LocalSet(INDEX),
                            W::Br(0),
                            W::End,
                            W::End,
                        ]);
                    }
                }
                if kind == 10 || kind == 13 {
                    literal!("='");
                    value!(TEXT, true);
                    literal!("'");
                } else {
                    literal!(">");
                }
            }
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::Return);
    exceptions::close_catch(code);
    let io = linker.exception(Builtin::IOException);
    code.extend([
        W::LocalTee(TEMP),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let error = error_fields(W::LocalGet(TEMP), NO_REF, linker, code);
    code.extend([NO_REF, W::LocalGet(TEMP), W::StructNew(error), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD, ValType::I32])
}

// Escape ampersands first so the subsequent character references survive.
// Attribute whitespace must survive the parser's normalization on re-read.
fn escaped<R: Read + Seek>(
    attribute: bool,
    replace: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let mut substitute = |from: &str, to: &str| {
        code.extend([
            W::Call(concat::word(from, linker)),
            W::Call(concat::word(to, linker)),
            W::Call(replace),
        ]);
    };
    substitute("&", "&amp;");
    substitute("<", "&lt;");
    substitute(">", "&gt;");
    substitute("\"", "&quot;");
    if attribute {
        substitute("'", "&apos;");
        substitute("\t", "&#x9;");
        substitute("\n", "&#xA;");
        substitute("\r", "&#xD;");
    }
}

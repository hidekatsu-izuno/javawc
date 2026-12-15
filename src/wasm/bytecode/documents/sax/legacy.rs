//! SAX1 interfaces, the JAXP legacy view and SAX1/SAX2 adapters.
use super::*;
use crate::wasm::bytecode::instant::static_call;

mod adapter;

pub(super) const PARSER_TYPE: &str = "()Lorg/xml/sax/Parser;";
pub(super) const SET_DOCUMENT: &str = "(Lorg/xml/sax/DocumentHandler;)V";
const SET_CONTENT: &str = "(Lorg/xml/sax/ContentHandler;)V";
const URI_PARSE: &str = "(Ljava/lang/String;)V";
const OLD_START: &str = "(Ljava/lang/String;Lorg/xml/sax/AttributeList;)V";
const LOCALE: &str = "(Ljava/util/Locale;)V";
const READ_INDEX: &str = "(I)Ljava/lang/String;";
const READ_NAME: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const HANDLERS: [(&str, &str, u32); 3] = [
    (
        "setEntityResolver",
        "(Lorg/xml/sax/EntityResolver;)V",
        RESOLVER,
    ),
    ("setDTDHandler", "(Lorg/xml/sax/DTDHandler;)V", DTD),
    ("setErrorHandler", "(Lorg/xml/sax/ErrorHandler;)V", ERRORS),
];
type Signature = (&'static str, &'static str);
const EVENTS: &[Signature] = &[
    ("setDocumentLocator", SET_LOCATOR),
    ("startDocument", "()V"),
    ("endDocument", "()V"),
    ("characters", TEXT),
    ("ignorableWhitespace", TEXT),
    ("processingInstruction", TWO_STRINGS),
];
const OLD_EVENTS: &[Signature] = &[("startElement", OLD_START), ("endElement", URI_PARSE)];
const LEGACY: &[Signature] = &[
    ("setDocumentHandler", SET_DOCUMENT),
    ("setLocale", LOCALE),
    ("parse", PARSE),
    ("parse", URI_PARSE),
];
const ATTRS: &[Signature] = &[
    ("getLength", "()I"),
    ("getName", READ_INDEX),
    ("getType", READ_INDEX),
    ("getType", READ_NAME),
    ("getValue", READ_INDEX),
    ("getValue", READ_NAME),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Factory(bool),
    Dispatch(Signature),
}
impl Method {
    pub(super) fn operation_signatures(owner: Class) -> impl Iterator<Item = Signature> {
        let mut methods: Vec<Signature> = Vec::new();
        match owner {
            SaxAttributeList | SaxLegacyAttributes => methods.extend_from_slice(ATTRS),
            SaxAttributesImpl => methods.push(("getName", READ_INDEX)),
            SaxDocumentHandler | SaxHandlerBase | SaxParserAdapter => {
                methods.extend_from_slice(EVENTS);
                methods.extend_from_slice(OLD_EVENTS);
                if owner == SaxHandlerBase {
                    methods.extend([("<init>","()V"),("warning",ERROR),("error",ERROR),("fatalError",ERROR),("resolveEntity",RESOLVE_ENTITY),("notationDecl",ELEMENT),("unparsedEntityDecl","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V")]);
                } else if owner == SaxParserAdapter {
                    methods.extend([
                        ("<init>", "()V"),
                        ("<init>", "(Lorg/xml/sax/Parser;)V"),
                        ("setFeature", SET_FEATURE),
                        ("getFeature", GET_FEATURE),
                        ("getProperty", GET_PROPERTY),
                        ("setProperty", SET_PROPERTY),
                        ("setContentHandler", SET_CONTENT),
                        ("getContentHandler", "()Lorg/xml/sax/ContentHandler;"),
                        ("getDTDHandler", "()Lorg/xml/sax/DTDHandler;"),
                        ("getEntityResolver", "()Lorg/xml/sax/EntityResolver;"),
                        ("getErrorHandler", "()Lorg/xml/sax/ErrorHandler;"),
                        ("parse", PARSE),
                        ("parse", URI_PARSE),
                    ]);
                }
            }
            SaxLegacyParser | SaxXmlReaderAdapter => {
                methods.extend_from_slice(LEGACY);
                if owner == SaxXmlReaderAdapter {
                    methods.extend_from_slice(EVENTS);
                    methods.extend([
                        ("<init>", "()V"),
                        ("<init>", "(Lorg/xml/sax/XMLReader;)V"),
                        ("startElement", START_ELEMENT),
                        ("endElement", ELEMENT),
                        ("startPrefixMapping", TWO_STRINGS),
                        ("endPrefixMapping", URI_PARSE),
                        ("skippedEntity", URI_PARSE),
                    ]);
                }
            }
            SaxParserFactory => methods.extend([
                ("makeParser", PARSER_TYPE),
                ("makeParser", "(Ljava/lang/String;)Lorg/xml/sax/Parser;"),
            ]),
            SaxReader => methods.push(("parse", URI_PARSE)),
            SaxReaderImpl => methods.extend([
                ("parse", URI_PARSE),
                ("setDocumentHandler", SET_DOCUMENT),
                ("setLocale", LOCALE),
            ]),
            SaxParser | SaxParserImpl => {
                methods.push(("getParser", PARSER_TYPE));
                if owner == SaxParser {
                    methods.extend([
                        (
                            "parse",
                            "(Lorg/xml/sax/InputSource;Lorg/xml/sax/HandlerBase;)V",
                        ),
                        ("parse", "(Ljava/io/InputStream;Lorg/xml/sax/HandlerBase;)V"),
                        (
                            "parse",
                            "(Ljava/io/InputStream;Lorg/xml/sax/HandlerBase;Ljava/lang/String;)V",
                        ),
                        ("parse", "(Ljava/lang/String;Lorg/xml/sax/HandlerBase;)V"),
                        (
                            "parse",
                            "(Ljava/lang/String;Lorg/xml/sax/helpers/DefaultHandler;)V",
                        ),
                        ("parse", "(Ljava/io/File;Lorg/xml/sax/HandlerBase;)V"),
                        (
                            "parse",
                            "(Ljava/io/File;Lorg/xml/sax/helpers/DefaultHandler;)V",
                        ),
                    ]);
                }
            }
            _ => {}
        }
        if matches!(
            owner,
            SaxLegacyParser | SaxXmlReaderAdapter | SaxParserAdapter
        ) {
            methods.extend(HANDLERS.map(|(n, d, _)| (n, d)));
        }
        methods.into_iter()
    }
    pub(super) fn operation(owner: Class, name: &str, desc: &str) -> Option<Self> {
        if !matches!(
            owner,
            SaxAttributeList
                | SaxLegacyAttributes
                | SaxAttributesImpl
                | SaxDocumentHandler
                | SaxHandlerBase
                | SaxParserAdapter
                | SaxLegacyParser
                | SaxXmlReaderAdapter
                | SaxParserFactory
                | SaxReader
                | SaxReaderImpl
                | SaxParser
                | SaxParserImpl
        ) {
            return None;
        }
        let sig = Self::operation_signatures(owner).find(|&s| s == (name, desc))?;
        Some(if owner == SaxParserFactory {
            Self::Factory(desc == PARSER_TYPE)
        } else {
            Self::Dispatch(sig)
        })
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (name, d) = match self {
            Self::Factory(default) => {
                if default {
                    c.extend([
                        word("org.xml.sax.parser", l),
                        W::Call(static_call(
                            class,
                            Builtin::System,
                            "getProperty",
                            READ_NAME,
                            l,
                        )?),
                        W::LocalTee(0),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                    ]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::NullPointerException),
                        word("No value for sax.parser property", l),
                        c,
                    );
                    c.push(W::End);
                }
                super::filter::driver(class, SaxLegacyParser, l, c)?;
                return Ok(vec![PAYLOAD; if default { 2 } else { 1 }]);
            }
            Self::Dispatch(s) => s,
        };
        match owner {
            SaxHandlerBase => match name {
                "resolveEntity" => c.push(NO_REF),
                "fatalError" => {
                    nonnull_with(1, Builtin::NullPointerException, l, c);
                    c.extend([W::LocalGet(1), W::Throw(exceptions::TAG)])
                }
                _ => {}
            },
            SaxAttributesImpl | SaxLegacyAttributes => {
                if owner == SaxAttributesImpl {
                    c.push(W::LocalGet(0))
                } else {
                    field(class, 0, 0, c)
                }
                if name != "getLength" {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(call(
                    SaxAttributes,
                    if name == "getName" { "getQName" } else { name },
                    d,
                    l,
                )?));
            }
            SaxParserImpl => field(class, 0, 0, c),
            SaxParser => {
                nonnull_with(1, Builtin::IllegalArgumentException, l, c);
                if d.starts_with("(Ljava/io/File;") {
                    let file = Builtin::File;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(file, "toURI", "()Ljava/net/URI;", l)?),
                        W::Call(virtual_call(
                            Builtin::Http(crate::wasm::bytecode::http::Class::Uri),
                            "toASCIIString",
                            STRING,
                            l,
                        )?),
                        W::LocalSet(1),
                    ]);
                }
                if d.starts_with("(Ljava/io/File;") || d.starts_with("(Ljava/lang/String;") {
                    source(l, c);
                }
                return parse_with_handler(
                    d.starts_with("(Ljava/io/InputStream;"),
                    d.ends_with(";Ljava/lang/String;)V"),
                    d.contains("/HandlerBase;"),
                    l,
                    c,
                );
            }
            SaxReaderImpl => match name {
                "setDocumentHandler" => write(class, 0, DOCUMENT, W::LocalGet(1), c),
                "setLocale" => write(class, 0, LOCALE_SLOT, W::LocalGet(1), c),
                _ => parse_uri(SaxReader, l, c)?,
            },
            SaxXmlReaderAdapter | SaxParserAdapter => {
                return adapter::emit(class, owner, name, d, l, c);
            }
            _ => c.push(W::Unreachable),
        }
        Ok(vec![])
    }
}
fn source<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        NO_REF,
        NO_REF,
        W::LocalGet(1),
        NO_REF,
        NO_REF,
        W::StructNew(instance(InputSource, l)),
        W::LocalSet(1),
    ]);
}
fn parse_uri<R: Read + Seek>(api: Class, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    source(l, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(api, "parse", PARSE, l)?),
    ]);
    Ok(())
}
fn word<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}

//! JSON-P and JAXP entry points backed by native document handles.

mod array_reader;
mod builders;
pub(super) mod dom;
mod sax;
mod stax;
pub(super) mod streams;
mod transform;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, document as doc},
};

use super::{
    Body, enums,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard,
};

const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
const STRING: &str = "()Ljava/lang/String;";
const JSON_READER: &str = "(Ljava/io/InputStream;)Ljakarta/json/JsonReader;";
const JSON_CHAR_READER: &str = "(Ljava/io/Reader;)Ljakarta/json/JsonReader;";
const DOC_PARSE: &str = "(Ljava/io/InputStream;)Lorg/w3c/dom/Document;";
const GET_OBJECT: &str = "()Ljakarta/json/JsonObject;";
const GET_ARRAY: &str = "()Ljakarta/json/JsonArray;";
const GET_VALUE: &str = "()Ljakarta/json/JsonValue;";
const XML_NODE: &str = "()Lorg/w3c/dom/Node;";
const XML_ELEMENT: &str = "()Lorg/w3c/dom/Element;";
const TYPE: &str = "()Ljakarta/json/JsonValue$ValueType;";

pub(super) const TYPES: &[&str] = &[
    "ARRAY", "OBJECT", "STRING", "NUMBER", "TRUE", "FALSE", "NULL",
];
pub(super) const JSON_CONSTANTS: &[&str] = &[
    "NULL",
    "TRUE",
    "FALSE",
    "EMPTY_JSON_OBJECT",
    "EMPTY_JSON_ARRAY",
];

pub(super) fn json_constant_type(name: &str) -> Class {
    match name {
        "EMPTY_JSON_OBJECT" => Object,
        "EMPTY_JSON_ARRAY" => Array,
        _ => Value,
    }
}

pub(super) fn emit_json_constant<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (kind, bits, class) = match name {
        "NULL" => (doc::JSON_NULL, 0, Literal),
        "TRUE" => (doc::JSON_BOOLEAN, 1, Literal),
        "FALSE" => (doc::JSON_BOOLEAN, 0, Literal),
        "EMPTY_JSON_OBJECT" => (doc::JSON_EMPTY_OBJECT, 0, ObjectImpl),
        "EMPTY_JSON_ARRAY" => (doc::JSON_EMPTY_ARRAY, 0, ArrayImpl),
        _ => unreachable!("JSON value constant"),
    };
    code.extend([
        W::I32Const(kind),
        W::I64Const(bits),
        W::RefNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Array,
        }),
        W::Call(linker.import(Import::JsonValueNew)),
        W::StructNew(instance(class, linker)),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    ByteArrayOutput,
    StringWriter,
    Charset,
    StandardCharsets,
    UnsupportedEncoding,
    TransformFactory,
    TransformFactoryImpl,
    Transformer,
    TransformerImpl,
    Templates,
    TransformError,
    TransformConfigurationError,
    TransformFactoryError,
    TransformSource,
    TransformResult,
    DomSource,
    DomResult,
    StreamSource,
    StreamResult,
    OutputKeys,
    InputSource,
    UriResolver,
    TransformErrorListener,
    Json,
    Reader,
    ReaderImpl,
    CharacterReader,
    StringReader,
    CharArrayReader,
    Writer,
    WriterImpl,
    JsonNode,
    ObjectBuilder,
    ObjectBuilderImpl,
    ArrayBuilder,
    ArrayBuilderImpl,
    Value,
    Structure,
    Object,
    Array,
    String,
    Number,
    ValueType,
    ObjectImpl,
    ArrayImpl,
    StringImpl,
    NumberImpl,
    Literal,
    JsonError,
    JsonParsingError,
    Factory,
    Builder,
    Document,
    Element,
    Node,
    NodeList,
    Attr,
    NamedNodeMap,
    DocumentImpl,
    ElementImpl,
    NodeImpl,
    NodeListImpl,
    AttrImpl,
    AttributeMapImpl,
    DocumentFragment,
    CharacterData,
    Text,
    CData,
    Comment,
    ProcessingInstruction,
    FragmentImpl,
    CharacterDataImpl,
    TextImpl,
    CDataImpl,
    CommentImpl,
    ProcessingInstructionImpl,
    DomException,
    SaxError,
    SaxParsingError,
    SaxNotRecognized,
    SaxNotSupported,
    SaxFactory,
    SaxFactoryImpl,
    SaxParser,
    SaxParserImpl,
    SaxReader,
    SaxReaderImpl,
    SaxContentHandler,
    SaxErrorHandler,
    SaxDtdHandler,
    SaxEntityResolver,
    SaxDefaultHandler,
    SaxLexicalHandler,
    SaxDeclHandler,
    SaxEntityResolver2,
    SaxDefaultHandler2,
    SaxAttributes,
    SaxAttributesImpl,
    SaxLocator,
    SaxLocatorImpl,
    SaxContext,
    XmlInputFactory,
    XmlInputFactoryImpl,
    XmlStreamConstants,
    XmlStreamReader,
    XmlStreamReaderImpl,
    XmlStreamError,
    XmlLocation,
    XmlLocationImpl,
    XmlQualifiedName,
    XmlNamespaceContext,
    XmlNamespaceContextImpl,
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        ByteArrayOutput,
        StringWriter,
        Charset,
        StandardCharsets,
        UnsupportedEncoding,
        TransformFactory,
        TransformFactoryImpl,
        Transformer,
        TransformerImpl,
        Templates,
        TransformError,
        TransformConfigurationError,
        TransformFactoryError,
        TransformSource,
        TransformResult,
        DomSource,
        DomResult,
        StreamSource,
        StreamResult,
        OutputKeys,
        InputSource,
        UriResolver,
        TransformErrorListener,
        Json,
        Reader,
        ReaderImpl,
        CharacterReader,
        StringReader,
        CharArrayReader,
        Writer,
        WriterImpl,
        JsonNode,
        ObjectBuilder,
        ObjectBuilderImpl,
        ArrayBuilder,
        ArrayBuilderImpl,
        Value,
        Structure,
        Object,
        Array,
        String,
        Number,
        ValueType,
        ObjectImpl,
        ArrayImpl,
        StringImpl,
        NumberImpl,
        Literal,
        JsonError,
        JsonParsingError,
        Factory,
        Builder,
        Document,
        Element,
        Node,
        NodeList,
        Attr,
        NamedNodeMap,
        DocumentImpl,
        ElementImpl,
        NodeImpl,
        NodeListImpl,
        AttrImpl,
        AttributeMapImpl,
        DocumentFragment,
        CharacterData,
        Text,
        CData,
        Comment,
        ProcessingInstruction,
        FragmentImpl,
        CharacterDataImpl,
        TextImpl,
        CDataImpl,
        CommentImpl,
        ProcessingInstructionImpl,
        DomException,
        SaxError,
        SaxParsingError,
        SaxNotRecognized,
        SaxNotSupported,
        SaxFactory,
        SaxFactoryImpl,
        SaxParser,
        SaxParserImpl,
        SaxReader,
        SaxReaderImpl,
        SaxContentHandler,
        SaxErrorHandler,
        SaxDtdHandler,
        SaxEntityResolver,
        SaxDefaultHandler,
        SaxLexicalHandler,
        SaxDeclHandler,
        SaxEntityResolver2,
        SaxDefaultHandler2,
        SaxAttributes,
        SaxAttributesImpl,
        SaxLocator,
        SaxLocatorImpl,
        SaxContext,
        XmlInputFactory,
        XmlInputFactoryImpl,
        XmlStreamConstants,
        XmlStreamReader,
        XmlStreamReaderImpl,
        XmlStreamError,
        XmlLocation,
        XmlLocationImpl,
        XmlQualifiedName,
        XmlNamespaceContext,
        XmlNamespaceContextImpl,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ByteArrayOutput => "java/io/ByteArrayOutputStream",
            StringWriter => "java/io/StringWriter",
            Charset => "java/nio/charset/Charset",
            StandardCharsets => "java/nio/charset/StandardCharsets",
            UnsupportedEncoding => "java/io/UnsupportedEncodingException",
            TransformFactory => "javax/xml/transform/TransformerFactory",
            TransformFactoryImpl => "javawc/internal/XmlTransformerFactory",
            Transformer => "javax/xml/transform/Transformer",
            TransformerImpl => "javawc/internal/XmlTransformer",
            Templates => "javax/xml/transform/Templates",
            TransformError => "javax/xml/transform/TransformerException",
            TransformConfigurationError => "javax/xml/transform/TransformerConfigurationException",
            TransformFactoryError => "javax/xml/transform/TransformerFactoryConfigurationError",
            TransformSource => "javax/xml/transform/Source",
            TransformResult => "javax/xml/transform/Result",
            DomSource => "javax/xml/transform/dom/DOMSource",
            DomResult => "javax/xml/transform/dom/DOMResult",
            StreamSource => "javax/xml/transform/stream/StreamSource",
            StreamResult => "javax/xml/transform/stream/StreamResult",
            OutputKeys => "javax/xml/transform/OutputKeys",
            InputSource => "org/xml/sax/InputSource",
            UriResolver => "javax/xml/transform/URIResolver",
            TransformErrorListener => "javax/xml/transform/ErrorListener",
            Json => "jakarta/json/Json",
            Reader => "jakarta/json/JsonReader",
            ReaderImpl => "javawc/internal/JsonReader",
            CharacterReader => "java/io/Reader",
            StringReader => "java/io/StringReader",
            CharArrayReader => "java/io/CharArrayReader",
            Writer => "jakarta/json/JsonWriter",
            WriterImpl => "javawc/internal/JsonWriter",
            JsonNode => "javawc/internal/JsonValue",
            ObjectBuilder => "jakarta/json/JsonObjectBuilder",
            ObjectBuilderImpl => "javawc/internal/JsonObjectBuilder",
            ArrayBuilder => "jakarta/json/JsonArrayBuilder",
            ArrayBuilderImpl => "javawc/internal/JsonArrayBuilder",
            Value => "jakarta/json/JsonValue",
            Structure => "jakarta/json/JsonStructure",
            Object => "jakarta/json/JsonObject",
            Array => "jakarta/json/JsonArray",
            String => "jakarta/json/JsonString",
            Number => "jakarta/json/JsonNumber",
            ValueType => "jakarta/json/JsonValue$ValueType",
            ObjectImpl => "javawc/internal/JsonObject",
            ArrayImpl => "javawc/internal/JsonArray",
            StringImpl => "javawc/internal/JsonString",
            NumberImpl => "javawc/internal/JsonNumber",
            Literal => "javawc/internal/JsonLiteral",
            JsonError => "jakarta/json/JsonException",
            JsonParsingError => "jakarta/json/stream/JsonParsingException",
            Factory => "javax/xml/parsers/DocumentBuilderFactory",
            Builder => "javax/xml/parsers/DocumentBuilder",
            Document => "org/w3c/dom/Document",
            Element => "org/w3c/dom/Element",
            Node => "org/w3c/dom/Node",
            NodeList => "org/w3c/dom/NodeList",
            Attr => "org/w3c/dom/Attr",
            NamedNodeMap => "org/w3c/dom/NamedNodeMap",
            DocumentImpl => "javawc/internal/XmlDocument",
            ElementImpl => "javawc/internal/XmlElement",
            NodeImpl => "javawc/internal/XmlNode",
            NodeListImpl => "javawc/internal/XmlNodeList",
            AttrImpl => "javawc/internal/XmlAttribute",
            AttributeMapImpl => "javawc/internal/XmlAttributeMap",
            DocumentFragment => "org/w3c/dom/DocumentFragment",
            CharacterData => "org/w3c/dom/CharacterData",
            Text => "org/w3c/dom/Text",
            CData => "org/w3c/dom/CDATASection",
            Comment => "org/w3c/dom/Comment",
            ProcessingInstruction => "org/w3c/dom/ProcessingInstruction",
            FragmentImpl => "javawc/internal/XmlFragment",
            CharacterDataImpl => "javawc/internal/XmlCharacterData",
            TextImpl => "javawc/internal/XmlText",
            CDataImpl => "javawc/internal/XmlCData",
            CommentImpl => "javawc/internal/XmlComment",
            ProcessingInstructionImpl => "javawc/internal/XmlProcessingInstruction",
            DomException => "org/w3c/dom/DOMException",
            SaxError => "org/xml/sax/SAXException",
            SaxParsingError => "org/xml/sax/SAXParseException",
            SaxNotRecognized => "org/xml/sax/SAXNotRecognizedException",
            SaxNotSupported => "org/xml/sax/SAXNotSupportedException",
            SaxFactory => "javax/xml/parsers/SAXParserFactory",
            SaxFactoryImpl => "javawc/internal/FastSaxParserFactory",
            SaxParser => "javax/xml/parsers/SAXParser",
            SaxParserImpl => "javawc/internal/FastSaxParser",
            SaxReader => "org/xml/sax/XMLReader",
            SaxReaderImpl => "javawc/internal/FastSaxReader",
            SaxContentHandler => "org/xml/sax/ContentHandler",
            SaxErrorHandler => "org/xml/sax/ErrorHandler",
            SaxDtdHandler => "org/xml/sax/DTDHandler",
            SaxEntityResolver => "org/xml/sax/EntityResolver",
            SaxDefaultHandler => "org/xml/sax/helpers/DefaultHandler",
            SaxLexicalHandler => "org/xml/sax/ext/LexicalHandler",
            SaxDeclHandler => "org/xml/sax/ext/DeclHandler",
            SaxEntityResolver2 => "org/xml/sax/ext/EntityResolver2",
            SaxDefaultHandler2 => "org/xml/sax/ext/DefaultHandler2",
            SaxAttributes => "org/xml/sax/Attributes",
            SaxAttributesImpl => "javawc/internal/FastSaxAttributes",
            SaxLocator => "org/xml/sax/Locator",
            SaxLocatorImpl => "javawc/internal/FastSaxLocator",
            SaxContext => "javawc/internal/FastSaxContext",
            XmlInputFactory => "javax/xml/stream/XMLInputFactory",
            XmlInputFactoryImpl => "javawc/internal/FastXmlInputFactory",
            XmlStreamConstants => "javax/xml/stream/XMLStreamConstants",
            XmlStreamReader => "javax/xml/stream/XMLStreamReader",
            XmlStreamReaderImpl => "javawc/internal/FastXmlStreamReader",
            XmlStreamError => "javax/xml/stream/XMLStreamException",
            XmlLocation => "javax/xml/stream/Location",
            XmlLocationImpl => "javawc/internal/FastXmlLocation",
            XmlQualifiedName => "javax/xml/namespace/QName",
            XmlNamespaceContext => "javax/xml/namespace/NamespaceContext",
            XmlNamespaceContextImpl => "javawc/internal/FastXmlNamespaceContext",
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Reader
            | TransformSource
            | TransformResult
            | Templates
            | UriResolver
            | TransformErrorListener
            | Writer
            | Value
            | Structure
            | Object
            | Array
            | String
            | Number
            | Document
            | Element
            | Node
            | NodeList
            | Attr
            | NamedNodeMap
            | ObjectBuilder
            | ArrayBuilder
            | DocumentFragment
            | CharacterData
            | Text
            | CData
            | Comment
            | SaxReader
            | SaxContentHandler
            | SaxErrorHandler
            | SaxDtdHandler
            | SaxEntityResolver
            | SaxLexicalHandler
            | SaxDeclHandler
            | SaxEntityResolver2
            | SaxAttributes
            | SaxLocator
            | XmlStreamConstants
            | XmlStreamReader
            | XmlLocation
            | XmlNamespaceContext
            | ProcessingInstruction => PUBLIC | ABSTRACT | INTERFACE,
            Json | ValueType => PUBLIC | FINAL,
            CharacterReader | Transformer | TransformFactory | Charset | SaxFactory | SaxParser => {
                PUBLIC | ABSTRACT
            }
            XmlInputFactory => PUBLIC | ABSTRACT,
            ByteArrayOutput
            | StringWriter
            | DomSource
            | DomResult
            | StreamSource
            | StreamResult
            | InputSource
            | UnsupportedEncoding
            | TransformError
            | TransformConfigurationError
            | TransformFactoryError => PUBLIC,
            XmlStreamError | XmlQualifiedName => PUBLIC,
            StandardCharsets | OutputKeys => PUBLIC | FINAL,
            JsonNode | NodeImpl | CharacterDataImpl => ABSTRACT,
            TextImpl => 0,
            StringReader | CharArrayReader | SaxDefaultHandler | SaxDefaultHandler2 => PUBLIC,
            JsonError | JsonParsingError | Factory | Builder | SaxError | SaxParsingError
            | SaxNotRecognized | SaxNotSupported | DomException => PUBLIC,
            _ => FINAL,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            ValueType => Builtin::Enum,
            JsonError | DomException => Builtin::RuntimeException,
            DocumentImpl
            | ElementImpl
            | AttrImpl
            | FragmentImpl
            | CharacterDataImpl
            | ProcessingInstructionImpl => Builtin::Document(NodeImpl),
            TextImpl | CommentImpl => Builtin::Document(CharacterDataImpl),
            CDataImpl => Builtin::Document(TextImpl),
            JsonParsingError => Builtin::Document(JsonError),
            SaxError => Builtin::Exception,
            SaxParsingError | SaxNotRecognized | SaxNotSupported => Builtin::Document(SaxError),
            SaxFactoryImpl => Builtin::Document(SaxFactory),
            SaxParserImpl => Builtin::Document(SaxParser),
            SaxDefaultHandler2 => Builtin::Document(SaxDefaultHandler),
            XmlInputFactoryImpl => Builtin::Document(XmlInputFactory),
            XmlStreamError => Builtin::Exception,
            StringReader | CharArrayReader => Builtin::Document(CharacterReader),
            StringWriter => Builtin::Writer(super::writers::Class::Writer),
            ByteArrayOutput => Builtin::OutputStream,
            UnsupportedEncoding => Builtin::IOException,
            TransformError => Builtin::Exception,
            TransformConfigurationError => Builtin::Document(TransformError),
            TransformFactoryError => Builtin::Error,
            TransformFactoryImpl => Builtin::Document(TransformFactory),
            TransformerImpl => Builtin::Document(Transformer),
            ObjectImpl | ArrayImpl | StringImpl | NumberImpl | Literal => {
                Builtin::Document(JsonNode)
            }
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        use Builtin::Document as Api;
        match self {
            Reader | CharacterReader | Writer => &[Builtin::Closeable],
            ReaderImpl => &[Api(Reader)],
            DomSource | StreamSource => &[Api(TransformSource)],
            DomResult | StreamResult => &[Api(TransformResult)],
            WriterImpl => &[Api(Writer)],
            ObjectBuilderImpl => &[Api(ObjectBuilder)],
            ArrayBuilderImpl => &[Api(ArrayBuilder)],
            Structure | String | Number | Literal => &[Api(Value)],
            Object => &[Api(Structure)],
            Array => &[
                Api(Structure),
                Builtin::Collections(super::collections::Class::List),
            ],
            ObjectImpl => &[Api(Object)],
            ArrayImpl => &[Api(Array)],
            StringImpl => &[Api(String)],
            NumberImpl => &[Api(Number)],
            Document
            | Element
            | Attr
            | NodeImpl
            | DocumentFragment
            | CharacterData
            | ProcessingInstruction => &[Api(Node)],
            Text | Comment => &[Api(CharacterData)],
            CData => &[Api(Text)],
            FragmentImpl => &[Api(DocumentFragment)],
            CharacterDataImpl => &[Api(CharacterData)],
            TextImpl => &[Api(Text)],
            CDataImpl => &[Api(CData)],
            CommentImpl => &[Api(Comment)],
            ProcessingInstructionImpl => &[Api(ProcessingInstruction)],
            DocumentImpl => &[Api(Document)],
            ElementImpl => &[Api(Element)],
            NodeListImpl => &[Api(NodeList)],
            AttrImpl => &[Api(Attr), Api(NodeList)],
            AttributeMapImpl => &[Api(NamedNodeMap)],
            SaxReaderImpl => &[Api(SaxReader)],
            SaxAttributesImpl => &[Api(SaxAttributes)],
            SaxLocatorImpl => &[Api(SaxLocator)],
            SaxDefaultHandler => &[
                Api(SaxContentHandler),
                Api(SaxErrorHandler),
                Api(SaxDtdHandler),
                Api(SaxEntityResolver),
            ],
            SaxEntityResolver2 => &[Api(SaxEntityResolver)],
            SaxDefaultHandler2 => &[
                Api(SaxLexicalHandler),
                Api(SaxDeclHandler),
                Api(SaxEntityResolver2),
            ],
            XmlStreamReader => &[Api(XmlStreamConstants)],
            XmlStreamReaderImpl => &[Api(XmlStreamReader)],
            XmlLocationImpl => &[Api(XmlLocation)],
            XmlNamespaceContextImpl => &[Api(XmlNamespaceContext)],
            XmlQualifiedName => &[Builtin::Serializable],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Factory | Builder => &[ValType::I32],
            ReaderImpl => &[PAYLOAD, ValType::I32, ValType::I32],
            StringReader | WriterImpl => &[PAYLOAD, ValType::I32],
            CharArrayReader => array_reader::FIELDS,
            ByteArrayOutput | StringWriter => &[EXTERN],
            Charset => &[PAYLOAD],
            Transformer => &[EXTERN, PAYLOAD, PAYLOAD],
            TransformFactory => &[PAYLOAD, PAYLOAD, ValType::I32],
            DomSource => &[PAYLOAD; 2],
            DomResult | StreamResult => &[PAYLOAD; 3],
            StreamSource | InputSource => &[PAYLOAD; 5],
            JsonNode | ObjectBuilderImpl | ArrayBuilderImpl => &[EXTERN],
            NodeImpl | NodeListImpl | AttributeMapImpl => &[EXTERN, PAYLOAD],
            DocumentImpl | ElementImpl => &[PAYLOAD],
            DomException => &[ValType::I32],
            SaxFactory => &[ValType::I32],
            SaxParserImpl | SaxAttributesImpl => &[PAYLOAD],
            SaxReaderImpl => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
            ],
            SaxLocatorImpl | SaxParsingError => &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32],
            SaxContext => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            XmlInputFactory => &[ValType::I32],
            XmlStreamReaderImpl => &[EXTERN, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD],
            XmlLocationImpl => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32],
            XmlStreamError => &[PAYLOAD],
            XmlQualifiedName => &[PAYLOAD; 3],
            XmlNamespaceContextImpl => &[EXTERN],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    Open(bool),
    Abstract,
    ReaderInit(bool),
    ReaderReadOne,
    ReaderReadArray,
    StringReaderInit,
    StreamIo(streams::Op),
    Transform(transform::Op),
    Sax(sax::Method),
    Stax(stax::Method),
    StringReaderRead,
    StringReaderClose,
    ArrayReader(array_reader::Op),
    CreateWriter,
    WriteJson,
    CloseWriter,
    BuildJson(builders::Op),
    Read(i32),
    Close,
    Kind,
    As(i32),
    Size,
    Empty,
    Integral,
    IntValue,
    ConvertNumber(i32),
    Sub(i32, i32),
    Scalar(i32, i32),
    Text(i32, bool),
    Dom(dom::Op),
    NewFactory(bool),
    NamespaceSet,
    NamespaceGet,
    NewBuilder,
    Parse,
    Values,
    ValueOf,
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    op: Op,
    pub flags: u16,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Op;
        (Json, "createReader", JSON_READER) => Op::Open(false),
        (Json, "createReader", JSON_CHAR_READER) => Op::Open(true),
        (CharacterReader, "<init>", "()V") => Op::ReaderInit(false),
        (CharacterReader, "<init>", "(Ljava/lang/Object;)V") => Op::ReaderInit(true),
        (CharacterReader, "read", "()I") => Op::ReaderReadOne,
        (CharacterReader, "read", "([C)I") => Op::ReaderReadArray,
        (CharacterReader, "read", "([CII)I") => Op::Abstract,
        (CharacterReader, "close", "()V") => Op::Abstract,
        (StringReader, "<init>", "(Ljava/lang/String;)V") => Op::StringReaderInit,
        (StringReader, "read", "([CII)I") => Op::StringReaderRead,
        (StringReader, "close", "()V") => Op::StringReaderClose,
        (CharArrayReader, "<init>", "([C)V" | "([CII)V") => Op::ArrayReader(array_reader::Op::Init(descriptor == "([CII)V")),
        (CharArrayReader, "read", "([CII)I") => Op::ArrayReader(array_reader::Op::Read),
        (CharArrayReader, "skip", "(J)J") => Op::ArrayReader(array_reader::Op::Skip),
        (CharArrayReader, "ready", "()Z") => Op::ArrayReader(array_reader::Op::Ready),
        (CharArrayReader, "markSupported", "()Z") => Op::ArrayReader(array_reader::Op::MarkSupported),
        (CharArrayReader, "mark", "(I)V") => Op::ArrayReader(array_reader::Op::Mark),
        (CharArrayReader, "reset", "()V") => Op::ArrayReader(array_reader::Op::Reset),
        (CharArrayReader, "close", "()V") => Op::StringReaderClose,
        (Json, "createWriter", "(Ljava/io/OutputStream;)Ljakarta/json/JsonWriter;") => Op::CreateWriter,
        (Writer | WriterImpl, "writeArray", "(Ljakarta/json/JsonArray;)V") => Op::WriteJson,
        (Writer | WriterImpl, "writeObject", "(Ljakarta/json/JsonObject;)V") => Op::WriteJson,
        (Writer | WriterImpl, "write", "(Ljakarta/json/JsonStructure;)V" | "(Ljakarta/json/JsonValue;)V") => Op::WriteJson,
        (Writer | WriterImpl, "close", "()V") => Op::CloseWriter,
        (Reader | ReaderImpl, "read", "()Ljakarta/json/JsonStructure;") => Op::Read(-1),
        (Reader | ReaderImpl, "readObject", GET_OBJECT) => Op::Read(doc::OBJECT),
        (Reader | ReaderImpl, "readArray", GET_ARRAY) => Op::Read(doc::ARRAY),
        (Reader | ReaderImpl, "readValue", GET_VALUE) => Op::Read(0),
        (Reader | ReaderImpl, "close", "()V") => Op::Close,
        (Value | ObjectImpl | ArrayImpl | StringImpl | NumberImpl | Literal, "getValueType", TYPE) => Op::Kind,
        (Value | ObjectImpl | ArrayImpl | StringImpl | NumberImpl | Literal, "asJsonObject", GET_OBJECT) => Op::As(doc::OBJECT),
        (Value | ObjectImpl | ArrayImpl | StringImpl | NumberImpl | Literal, "asJsonArray", GET_ARRAY) => Op::As(doc::ARRAY),
        (Object | ObjectImpl | Array | ArrayImpl, "size", "()I") => Op::Size,
        (Object | ObjectImpl | Array | ArrayImpl, "isEmpty", "()Z") => Op::Empty,
        (Object | ObjectImpl, "containsKey", "(Ljava/lang/Object;)Z") => Op::Scalar(doc::MEMBER, 0),
        (Object | ObjectImpl, "get", "(Ljava/lang/Object;)Ljava/lang/Object;") => Op::Sub(doc::MEMBER, 0),
        (Object | ObjectImpl, "getJsonObject", "(Ljava/lang/String;)Ljakarta/json/JsonObject;") => Op::Sub(doc::MEMBER, doc::OBJECT),
        (Object | ObjectImpl, "getJsonArray", "(Ljava/lang/String;)Ljakarta/json/JsonArray;") => Op::Sub(doc::MEMBER, doc::ARRAY),
        (Object | ObjectImpl, "getJsonString", "(Ljava/lang/String;)Ljakarta/json/JsonString;") => Op::Sub(doc::MEMBER, doc::STRING),
        (Object | ObjectImpl, "getJsonNumber", "(Ljava/lang/String;)Ljakarta/json/JsonNumber;") => Op::Sub(doc::MEMBER, doc::NUMBER),
        (Object | ObjectImpl, "getString", "(Ljava/lang/String;)Ljava/lang/String;") => Op::Scalar(doc::MEMBER, doc::STRING),
        (Object | ObjectImpl, "getInt", "(Ljava/lang/String;)I") => Op::Scalar(doc::MEMBER, doc::NUMBER),
        (Object | ObjectImpl, "getBoolean", "(Ljava/lang/String;)Z") => Op::Scalar(doc::MEMBER, doc::TRUE),
        (Object | ObjectImpl, "isNull", "(Ljava/lang/String;)Z") => Op::Scalar(doc::MEMBER, doc::NULL),
        (Array | ArrayImpl, "get", "(I)Ljava/lang/Object;" | "(I)Ljakarta/json/JsonValue;") => Op::Sub(doc::ITEM, 0),
        (Array | ArrayImpl, "getJsonObject", "(I)Ljakarta/json/JsonObject;") => Op::Sub(doc::ITEM, doc::OBJECT),
        (Array | ArrayImpl, "getJsonArray", "(I)Ljakarta/json/JsonArray;") => Op::Sub(doc::ITEM, doc::ARRAY),
        (Array | ArrayImpl, "getJsonString", "(I)Ljakarta/json/JsonString;") => Op::Sub(doc::ITEM, doc::STRING),
        (Array | ArrayImpl, "getJsonNumber", "(I)Ljakarta/json/JsonNumber;") => Op::Sub(doc::ITEM, doc::NUMBER),
        (Array | ArrayImpl, "getString", "(I)Ljava/lang/String;") => Op::Scalar(doc::ITEM, doc::STRING),
        (Array | ArrayImpl, "getInt", "(I)I") => Op::Scalar(doc::ITEM, doc::NUMBER),
        (Array | ArrayImpl, "getBoolean", "(I)Z") => Op::Scalar(doc::ITEM, doc::TRUE),
        (Array | ArrayImpl, "isNull", "(I)Z") => Op::Scalar(doc::ITEM, doc::NULL),
        (String | StringImpl, "getString", STRING) => Op::Text(doc::STRING_VALUE, false),
        (Number | NumberImpl, "intValue", "()I") => Op::IntValue,
        (Number | NumberImpl, "intValueExact", "()I") => Op::ConvertNumber(doc::INT_EXACT),
        (Number | NumberImpl, "longValue", "()J") => Op::ConvertNumber(doc::LONG_VALUE),
        (Number | NumberImpl, "longValueExact", "()J") => Op::ConvertNumber(doc::LONG_EXACT),
        (Number | NumberImpl, "doubleValue", "()D") => Op::ConvertNumber(doc::DOUBLE_VALUE),
        (Number | NumberImpl, "isIntegral", "()Z") => Op::Integral,
        (ObjectImpl | ArrayImpl | StringImpl | NumberImpl | Literal, "toString", STRING) => Op::Text(doc::SERIALIZE, false),
        (ValueType, "values", "()[Ljakarta/json/JsonValue$ValueType;") => Op::Values,
        (ValueType, "valueOf", "(Ljava/lang/String;)Ljakarta/json/JsonValue$ValueType;") => Op::ValueOf,
        (Factory, "newInstance" | "newDefaultInstance", "()Ljavax/xml/parsers/DocumentBuilderFactory;") => Op::NewFactory(false),
        (Factory, "newNSInstance" | "newDefaultNSInstance", "()Ljavax/xml/parsers/DocumentBuilderFactory;") => Op::NewFactory(true),
        (Factory, "setNamespaceAware", "(Z)V") => Op::NamespaceSet,
        (Factory | Builder, "isNamespaceAware", "()Z") => Op::NamespaceGet,
        (Factory, "newDocumentBuilder", "()Ljavax/xml/parsers/DocumentBuilder;") => Op::NewBuilder,
        (Builder, "parse", DOC_PARSE) => Op::Parse,

    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if let Some(method) = stax::Method::find(class, name, descriptor) {
            return Some(Self {
                op: Op::Stax(method),
                flags: method.flags(),
            });
        }
        if let Some(method) = sax::Method::find(class, name, descriptor) {
            return Some(Self {
                op: Op::Sax(method),
                flags: method.flags(class),
            });
        }
        if let Some(operation) = streams::Op::find(class, name, descriptor) {
            return Some(Self {
                op: Op::StreamIo(operation),
                flags: operation.flags(class),
            });
        }
        if let Some(operation) = transform::Op::find(class, name, descriptor) {
            return Some(Self {
                op: Op::Transform(operation),
                flags: operation.flags(class),
            });
        }
        let op = match Self::operation(class, name, descriptor) {
            Some(op) => op,
            None => dom::Op::find(class, name, descriptor)
                .map(Op::Dom)
                .or_else(|| builders::Op::find(class, name, descriptor).map(Op::BuildJson))?,
        };
        let default = matches!(op, Op::As(_))
            || matches!(op, Op::BuildJson(operation) if operation.has_default());
        let flags = if matches!(op, Op::ReaderInit(_)) {
            crate::java::classfile::PROTECTED
        } else if matches!(
            op,
            Op::Open(_) | Op::CreateWriter | Op::NewFactory(_) | Op::Values | Op::ValueOf
        ) || matches!(op, Op::BuildJson(operation) if operation.is_static())
        {
            PUBLIC | STATIC
        } else if matches!(op, Op::Abstract) || class.access() & INTERFACE != 0 && !default {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        };
        Some(Self { op, flags })
    }

    pub fn since(self) -> u16 {
        match self.op {
            Op::StreamIo(operation) => operation.since(),
            Op::Transform(operation) => operation.since(),
            Op::Sax(operation) => operation.since(),
            Op::Stax(operation) => operation.since(),
            _ => 8,
        }
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(dom::Op::operation_signatures(class))
            .chain(transform::Op::operation_signatures(class))
            .chain(streams::Op::operation_signatures(class))
            .chain(builders::Op::operation_signatures(class))
            .chain(sax::Method::operation_signatures(class))
            .chain(sax::Method::attributes_signatures(class))
            .chain(stax::Method::operation_signatures(class))
            .chain(stax::Method::qname_signatures(class))
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self.op {
            Op::Sax(method) => locals.extend(method.emit(class, owner, linker, &mut code)?),
            Op::Stax(method) => locals.extend(method.emit(class, linker, &mut code)?),
            Op::Transform(operation) => {
                locals.extend(operation.emit(class, owner, linker, &mut code)?)
            }
            Op::StreamIo(operation) => {
                locals.extend(operation.emit(class, owner, linker, &mut code)?)
            }

            Op::BuildJson(operation) if owner.access() & INTERFACE != 0 => {
                operation.emit_default(linker, &mut code)?;
            }
            Op::BuildJson(operation) => locals.extend(operation.emit(class, linker, &mut code)?),
            Op::Dom(operation) => locals.extend(operation.emit(class, owner, linker, &mut code)?),
            Op::Open(characters) => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(i32::from(characters)),
                    W::StructNew(instance(ReaderImpl, linker)),
                ]);
            }
            Op::Abstract => code.push(W::Unreachable),
            Op::ReaderInit(lock) => {
                if lock {
                    nonnull(1, linker, &mut code);
                }
            }
            Op::ReaderReadOne => {
                let chars = linker.classes.load("[C")?;
                let read = virtual_call(
                    Builtin::Document(CharacterReader),
                    "read",
                    "([CII)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::ArrayNewDefault(chars),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32Const(1),
                    W::Call(read),
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(-1),
                    W::Else,
                    W::LocalGet(1),
                    cast(chars),
                    W::I32Const(0),
                    W::ArrayGetU(chars),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
            Op::ReaderReadArray => {
                nonnull(1, linker, &mut code);
                let chars = linker.classes.load("[C")?;
                let read = virtual_call(
                    Builtin::Document(CharacterReader),
                    "read",
                    "([CII)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(chars),
                    W::ArrayLen,
                    W::Call(read),
                ]);
            }
            Op::StringReaderInit => {
                nonnull(1, linker, &mut code);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(standard::text(
                    1,
                    linker.runtime_string(),
                    linker.classes.load("[C")?,
                ));
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                });
            }
            Op::StringReaderRead => {
                string_reader_range(class, None, linker, &mut code)?;
                locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
            }
            Op::ArrayReader(operation) => {
                locals.extend(operation.emit(class, linker, &mut code)?);
            }
            Op::StringReaderClose => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::RefNull(RefType::EQREF.heap_type),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                ]);
            }
            Op::CreateWriter => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::StructNew(instance(WriterImpl, linker)),
                ]);
            }
            Op::WriteJson => {
                field(class, 1, 0, &mut code);
                code.push(W::If(BlockType::Empty));
                throw(Builtin::IllegalStateException, linker, &mut code);
                code.push(W::End);
                nonnull(1, linker, &mut code);
                let node = linker.classes.load_builtin(Builtin::Document(JsonNode));
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(node)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::Document(JsonError), linker, &mut code);
                code.push(W::End);
                set_flag(class, 1, &mut code);
                field(class, 0, 0, &mut code);
                field(node, 0, 1, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(0),
                    W::ArrayNewDefault(linker.classes.load("[B")?),
                    W::Call(linker.import(Import::DocumentSerialize)),
                    W::Call(virtual_call(
                        Builtin::OutputStream,
                        "write",
                        "([B)V",
                        linker,
                    )?),
                ]);
            }
            Op::CloseWriter => {
                field(class, 1, 0, &mut code);
                code.extend([W::I32Const(2), W::I32Ne, W::If(BlockType::Empty)]);
                set_flag(class, 2, &mut code);
                field(class, 0, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(Builtin::OutputStream, "close", "()V", linker)?),
                    W::End,
                ]);
            }
            Op::Close => {
                field(class, 1, 0, &mut code);
                code.extend([W::I32Const(2), W::I32Ne, W::If(BlockType::Empty)]);
                set_flag(class, 2, &mut code);
                field(class, 2, 0, &mut code);
                code.push(W::If(BlockType::Empty));
                for (position, stream) in [Builtin::Document(CharacterReader), Builtin::InputStream]
                    .into_iter()
                    .enumerate()
                {
                    if position != 0 {
                        code.push(W::Else);
                    }
                    field(class, 0, 0, &mut code);
                    code.push(W::Call(virtual_call(stream, "close", "()V", linker)?));
                }
                code.extend([W::End, W::End]);
            }
            Op::Read(_) | Op::Parse => {
                let xml = matches!(self.op, Op::Parse);
                let expected = match self.op {
                    Op::Read(expected) => expected,
                    _ => doc::DOCUMENT,
                };
                let base = if xml { 2 } else { 1 };
                let (input, kind, handle) = (base, base + 1, base + 2);
                locals.extend([PAYLOAD, ValType::I32, EXTERN, PAYLOAD, EXTERN, ValType::I32]);
                if xml {
                    nonnull_with(1, Builtin::IllegalArgumentException, linker, &mut code);
                    code.push(W::LocalGet(1));
                } else {
                    field(class, 1, 0, &mut code);
                    code.extend([W::If(BlockType::Empty)]);
                    throw(Builtin::IllegalStateException, linker, &mut code);
                    code.push(W::End);
                    set_flag(class, 1, &mut code);
                    field(class, 0, 0, &mut code);
                }
                code.push(W::LocalSet(input));
                if !xml {
                    field(class, 2, 0, &mut code);
                    code.push(W::If(BlockType::Result(EXTERN)));
                    read_stream(input, base + 3, true, linker, &mut code)?;
                    code.push(W::Else);
                }
                read_stream(input, base + 3, false, linker, &mut code)?;
                if !xml {
                    code.extend([W::End, W::RefAsNonNull]);
                }
                if xml {
                    field(class, 0, 0, &mut code);
                    code.extend([W::I32Const(doc::XML), W::I32Add]);
                } else {
                    code.push(W::I32Const(doc::JSON));
                }
                code.extend([
                    W::Call(linker.import(Import::DocumentParse)),
                    W::LocalSet(handle),
                    W::LocalSet(kind),
                ]);
                if expected == -1 {
                    code.extend([
                        W::LocalGet(kind),
                        W::I32Const(doc::OBJECT),
                        W::I32Eq,
                        W::LocalGet(kind),
                        W::I32Const(doc::ARRAY),
                        W::I32Eq,
                        W::I32Or,
                        W::I32Eqz,
                    ]);
                } else if expected == 0 {
                    code.extend([W::LocalGet(kind), W::I32Eqz]);
                } else {
                    code.extend([W::LocalGet(kind), W::I32Const(expected), W::I32Ne]);
                }
                code.push(W::If(BlockType::Empty));
                throw(
                    Builtin::Document(if xml {
                        SaxParsingError
                    } else {
                        JsonParsingError
                    }),
                    linker,
                    &mut code,
                );
                code.push(W::End);
                if xml {
                    code.push(W::LocalGet(handle));
                    dom::new_document(linker, &mut code)?;
                } else {
                    wrap(kind, handle, linker, &mut code);
                }
            }
            Op::NewFactory(namespace) => code.extend([
                W::I32Const(i32::from(namespace)),
                W::StructNew(instance(Factory, linker)),
            ]),
            Op::NamespaceSet => code.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: 0,
                },
            ]),
            Op::NamespaceGet => field(class, 0, 0, &mut code),
            Op::NewBuilder => {
                field(class, 0, 0, &mut code);
                code.push(W::StructNew(instance(Builder, linker)));
            }
            Op::As(kind) => {
                let implementation = instance(
                    if kind == doc::OBJECT {
                        ObjectImpl
                    } else {
                        ArrayImpl
                    },
                    linker,
                );
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(implementation)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::ClassCastException, linker, &mut code);
                code.extend([W::End, W::LocalGet(0)]);
            }
            Op::Kind => {
                let builtin = Builtin::Document(ValueType);
                let owner_id = linker.classes.load_builtin(builtin);
                code.push(W::Call(linker.initialize(owner_id)));
                let fixed = match owner {
                    ObjectImpl => Some("OBJECT"),
                    ArrayImpl => Some("ARRAY"),
                    StringImpl => Some("STRING"),
                    NumberImpl => Some("NUMBER"),
                    _ => None,
                };
                if let Some(name) = fixed {
                    code.push(W::GlobalGet(linker.object_constant(builtin, name).index));
                } else {
                    field(class, 0, 0, &mut code);
                    code.extend([
                        W::RefAsNonNull,
                        W::I32Const(doc::NODE_TYPE),
                        W::Call(linker.import(Import::DocumentInt)),
                        W::LocalSet(1),
                    ]);
                    locals.push(ValType::I32);
                    for (kind, name) in [(doc::TRUE, "TRUE"), (doc::FALSE, "FALSE")] {
                        code.extend([
                            W::LocalGet(1),
                            W::I32Const(kind),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            W::GlobalGet(linker.object_constant(builtin, name).index),
                            W::Return,
                            W::End,
                        ]);
                    }
                    code.push(W::GlobalGet(linker.object_constant(builtin, "NULL").index));
                }
            }
            Op::Values => enums::values(Builtin::Document(ValueType), linker, &mut code)?,
            Op::ValueOf => enums::value_of(Builtin::Document(ValueType), linker, &mut code),
            Op::Size | Op::Empty | Op::IntValue | Op::Integral => {
                let op = match self.op {
                    Op::IntValue => doc::INT_VALUE,
                    Op::Integral => doc::INTEGRAL,
                    _ => doc::SIZE,
                };
                field(class, 0, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(op),
                    W::Call(linker.import(Import::DocumentInt)),
                ]);
                if matches!(self.op, Op::Empty) {
                    code.push(W::I32Eqz);
                }
            }
            Op::ConvertNumber(op) => {
                field(class, 0, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(op),
                    W::Call(linker.import(Import::DocumentNumber)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::ArithmeticException, linker, &mut code);
                code.push(W::End);
                match op {
                    doc::INT_EXACT => code.push(W::I32WrapI64),
                    doc::DOUBLE_VALUE => code.push(W::F64ReinterpretI64),
                    _ => {}
                }
            }
            Op::Text(op, argument) => {
                field(class, 0, 0, &mut code);
                text(op, argument, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Op::Sub(op, expected) | Op::Scalar(op, expected) => {
                let scalar = matches!(self.op, Op::Scalar(_, _));
                let arg = matches!(op, doc::MEMBER | doc::ITEM);
                let kind = if arg { 2 } else { 1 };
                let handle = kind + 1;
                locals.extend([ValType::I32, EXTERN]);
                if scalar && expected == doc::STRING {
                    locals.push(PAYLOAD);
                }
                field(class, 0, 0, &mut code);
                code.extend([W::RefAsNonNull, W::I32Const(op)]);
                if op == doc::MEMBER {
                    if op == doc::MEMBER && expected == 0 {
                        let string = linker.runtime_string();
                        code.extend([
                            W::LocalGet(1),
                            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(string)),
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                        ]);
                        code.push(if scalar {
                            W::I32Const(0)
                        } else {
                            W::RefNull(RefType::EQREF.heap_type)
                        });
                        code.extend([W::Return, W::End]);
                    } else {
                        nonnull(1, linker, &mut code);
                    }
                    code.extend(standard::text(
                        1,
                        linker.runtime_string(),
                        linker.classes.load("[C")?,
                    ));
                } else {
                    code.push(W::RefNull(wasm_encoder::HeapType::Abstract {
                        shared: false,
                        ty: wasm_encoder::AbstractHeapType::Array,
                    }));
                }
                code.push(if op == doc::ITEM {
                    W::LocalGet(1)
                } else {
                    W::I32Const(0)
                });
                code.extend([
                    W::Call(linker.import(Import::DocumentNode)),
                    W::LocalSet(handle),
                    W::LocalSet(kind),
                ]);
                if op == doc::ITEM || scalar && expected != 0 {
                    code.extend([W::LocalGet(kind), W::I32Eqz, W::If(BlockType::Empty)]);
                    throw(
                        if op == doc::ITEM {
                            Builtin::IndexOutOfBoundsException
                        } else {
                            Builtin::NullPointerException
                        },
                        linker,
                        &mut code,
                    );
                    code.push(W::End);
                }
                if expected != 0 && !(scalar && expected == doc::NULL) {
                    code.extend([
                        W::LocalGet(kind),
                        W::I32Const(expected),
                        W::I32Ne,
                        W::LocalGet(kind),
                        W::I32Const(if expected == doc::TRUE { doc::FALSE } else { 0 }),
                        W::I32Ne,
                        W::I32And,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::ClassCastException, linker, &mut code);
                    code.push(W::End);
                }
                if !scalar {
                    wrap(kind, handle, linker, &mut code);
                } else {
                    match expected {
                        doc::STRING => {
                            code.push(W::LocalGet(handle));
                            text_at(doc::STRING_VALUE, false, handle + 1, linker, &mut code)?;
                        }
                        doc::NUMBER => code.extend([
                            W::LocalGet(handle),
                            W::RefAsNonNull,
                            W::I32Const(doc::INT_VALUE),
                            W::Call(linker.import(Import::DocumentInt)),
                        ]),
                        doc::TRUE | doc::NULL => {
                            code.extend([W::LocalGet(kind), W::I32Const(expected), W::I32Eq])
                        }
                        _ => code.extend([W::LocalGet(kind), W::I32Const(0), W::I32Ne]),
                    }
                }
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Document(class))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(wasm_encoder::HeapType::Concrete(class))
}

pub(super) fn field(class: u32, index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn set_flag(class: u32, value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(value),
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
    ]);
}

pub(super) fn throw<R: Read + Seek>(
    class: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::throw_new(linker.exception(class)));
}

pub(super) fn nonnull<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull_with(local, Builtin::NullPointerException, linker, code);
}

pub(super) fn nonnull_with<R: Read + Seek>(
    local: u32,
    error: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(error, linker, code);
    code.push(W::End);
}

pub(super) fn virtual_call<R: Read + Seek>(
    class: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: class.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(0, &method, class.is_interface())?.0)
}

pub(super) fn read_stream<R: Read + Seek>(
    input: u32,
    array: u32,
    characters: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SIZE: i32 = 16 * 1024;
    let (array_type, stream, descriptor) = if characters {
        ("[C", Builtin::Document(CharacterReader), "([CII)I")
    } else {
        ("[B", Builtin::InputStream, "([BII)I")
    };
    let array_type = linker.classes.load(array_type)?;
    let (buffer, count) = (array + 1, array + 2);
    let read = virtual_call(stream, "read", descriptor, linker)?;
    code.extend([
        W::I32Const(SIZE),
        W::ArrayNewDefault(array_type),
        W::LocalSet(array),
        W::I32Const(i32::from(characters)),
        W::Call(linker.import(Import::DocumentBuffer)),
        W::LocalSet(buffer),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(input),
        W::LocalGet(array),
        W::I32Const(0),
        W::I32Const(SIZE),
        W::Call(read),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(buffer),
        W::RefAsNonNull,
        W::LocalGet(array),
        cast(array_type),
        W::LocalGet(count),
        W::Call(linker.import(Import::DocumentAppend)),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(buffer),
        W::RefAsNonNull,
    ]);
    Ok(())
}

fn string_reader_range<R: Read + Seek>(
    class: u32,
    limit: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const SOURCE: u32 = 4;
    const POSITION: u32 = 5;
    const COUNT: u32 = 6;
    let chars = linker.classes.load("[C")?;
    field(class, 0, 0, code);
    code.push(W::LocalSet(SOURCE));
    if limit.is_some() {
        array_reader::ensure_open(SOURCE, linker, code);
    } else {
        nonnull_with(SOURCE, Builtin::IOException, linker, code);
    }
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(chars),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::LocalGet(2),
        W::I32LtU,
        W::LocalGet(COUNT),
        W::LocalGet(2),
        W::I32Sub,
        W::LocalGet(3),
        W::I32LtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, 1, 0, code);
    code.push(W::LocalSet(POSITION));
    if let Some(limit) = limit {
        field(class, limit, 0, code);
    } else {
        code.extend([W::LocalGet(SOURCE), cast(chars), W::ArrayLen]);
    }
    code.extend([
        W::LocalGet(POSITION),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(COUNT),
        W::LocalGet(3),
        W::LocalGet(COUNT),
        W::LocalGet(3),
        W::I32LtU,
        W::Select,
        W::LocalSet(COUNT),
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(SOURCE),
        cast(chars),
        W::LocalGet(POSITION),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(0),
        cast(class),
        W::LocalGet(POSITION),
        W::LocalGet(COUNT),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
        W::LocalGet(COUNT),
    ]);
    Ok(())
}

fn wrap<R: Read + Seek>(
    kind: u32,
    handle: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let classes = [
        (doc::OBJECT, ObjectImpl),
        (doc::ARRAY, ArrayImpl),
        (doc::STRING, StringImpl),
        (doc::NUMBER, NumberImpl),
    ];
    for (tag, class) in classes {
        code.extend([
            W::LocalGet(kind),
            W::I32Const(tag),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(handle),
            W::StructNew(instance(class, linker)),
            W::Return,
            W::End,
        ]);
    }
    let builtin = Builtin::Document(Value);
    for (tag, name) in [
        (doc::TRUE, "TRUE"),
        (doc::FALSE, "FALSE"),
        (doc::NULL, "NULL"),
    ] {
        let constant = linker.object_constant(builtin, name);
        code.extend([
            W::LocalGet(kind),
            W::I32Const(tag),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.initialize(constant.owner)),
            W::GlobalGet(constant.index),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::RefNull(RefType::EQREF.heap_type));
}

fn text<R: Read + Seek>(
    op: i32,
    argument: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    text_at(op, argument, if argument { 2 } else { 1 }, linker, code)
}

fn text_at<R: Read + Seek>(
    op: i32,
    argument: bool,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::RefAsNonNull, W::I32Const(op)]);
    if argument {
        nonnull(1, linker, code);
        code.extend(standard::text(1, string, chars));
    } else {
        code.push(W::RefNull(wasm_encoder::HeapType::Abstract {
            shared: false,
            ty: wasm_encoder::AbstractHeapType::Array,
        }));
    }
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::DocumentText)),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(RefType::EQREF.heap_type),
        W::Else,
        W::LocalGet(result),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(())
}

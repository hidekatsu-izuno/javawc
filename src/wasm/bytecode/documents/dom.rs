//! The Java DOM object model over the runtime's stable node IDs.

mod extensions;
pub(super) use extensions::filter_event;
pub(super) mod level3;
use extensions::{Direction::*, events::Mutation};
use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::archive_runtime::{Import, document as doc};

use super::{
    Body, Builtin, Class, Class::*, EXTERN, Linker, PAYLOAD, STRING, XML_ELEMENT, XML_NODE, field,
    instance, nonnull, standard,
};
use crate::wasm::bytecode::{
    Signature, Value,
    exceptions::{self, TAG, THROWABLE_FIELDS},
};

pub(in crate::wasm::bytecode) const EXCEPTION_CODE: u32 = THROWABLE_FIELDS.len() as u32;

const REPLACED_CHILD: u32 = 10;
const NODES: &str = "()Lorg/w3c/dom/NodeList;";
const ATTRIBUTES: &str = "()Lorg/w3c/dom/NamedNodeMap;";
const DOCUMENT: &str = "()Lorg/w3c/dom/Document;";
const NODE_ARG: &str = "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;";
const NODE_ARGS: &str = "(Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;";
const SET_STRING: &str = "(Ljava/lang/String;)V";
const STRING_ARG: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const STRING_ARGS: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const NULL_CHARS: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Array,
});

#[derive(Clone, Copy)]
pub(super) enum Query {
    NoName,
    Name,
    Namespace,
    Index,
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Extension(extensions::Action),
    Level3(level3::Action),
    NewDocument,
    NewDoctype,
    DoctypeOwner,
    DeclarationMap(Class),
    ReadOnly,
    Create(i32),
    Select(i32, Query),
    Text(i32, Query),
    Int(i32),
    Owner,
    Same,
    Compare(bool),
    Mutate(i32),
    Set(i32),
    AttributeMap,
    EditAttribute(i32, Query),
    AttrChildren,
    Copy(bool),
    Adopt,
    Normalize,
    SetStrict,
    Characters(i32),
    Exception,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (Document | DocumentImpl, "getInputEncoding", STRING) => Self::Text(doc::DOM_INPUT_ENCODING, Query::NoName),
        (Document | DocumentImpl, "getXmlEncoding", STRING) => Self::Text(doc::DOM_XML_ENCODING, Query::NoName),
        (Document | DocumentImpl, "getXmlVersion", STRING) => Self::Text(doc::DOM_VERSION, Query::NoName),
        (Document | DocumentImpl, "getDocumentURI", STRING) => Self::Text(doc::DOM_URI, Query::NoName),
        (Document | DocumentImpl, "setDocumentURI", SET_STRING) => Self::Set(doc::DOM_URI),
        (Document | DocumentImpl, "setXmlVersion", SET_STRING) => Self::Set(doc::DOM_VERSION),
        (Document | DocumentImpl, "getXmlStandalone", "()Z") => Self::Int(doc::DOM_STANDALONE),
        (Document | DocumentImpl, "setXmlStandalone", "(Z)V") => Self::Level3(level3::Action::Standalone),
        (Document | DocumentImpl, "renameNode", "(Lorg/w3c/dom/Node;Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::Level3(level3::Action::Rename),
        (Document | DocumentImpl, "getDomConfig", "()Lorg/w3c/dom/DOMConfiguration;") => Self::Level3(level3::Action::Config),
        (Node | NodeImpl, "isSupported", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::Level3(level3::Action::Feature(false)),
        (Node | NodeImpl, "getFeature", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;") => Self::Level3(level3::Action::Feature(true)),
        (Node | NodeImpl, "getUserData", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Level3(level3::Action::Data(false)),
        (Node | NodeImpl, "setUserData", "(Ljava/lang/String;Ljava/lang/Object;Lorg/w3c/dom/UserDataHandler;)Ljava/lang/Object;") => Self::Level3(level3::Action::Data(true)),
        (UserDataHandler, "handle", "(SLjava/lang/String;Ljava/lang/Object;Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Abstract),
        (Element | ElementImpl | Attr | AttrImpl, "getSchemaTypeInfo", "()Lorg/w3c/dom/TypeInfo;") => Self::Level3(level3::Action::Type),
        (AttrImpl | ElementImpl, "getTypeName", STRING) => Self::Text(doc::DOM_TYPE_NAME, Query::NoName),
        (AttrImpl | ElementImpl, "getTypeNamespace", STRING) => Self::Text(doc::DOM_TYPE_NAMESPACE, Query::NoName),
        (TypeInfo | DomTypeImpl, "getTypeName", STRING) => Self::Level3(level3::Action::SchemaName(0)),
        (TypeInfo | DomTypeImpl, "getTypeNamespace", STRING) => Self::Level3(level3::Action::SchemaName(1)),
        (AttrImpl | ElementImpl, "isDerivedFrom", "(Ljava/lang/String;Ljava/lang/String;I)Z") => Self::Level3(level3::Action::Derived),
        (TypeInfo | DomTypeImpl, "isDerivedFrom", "(Ljava/lang/String;Ljava/lang/String;I)Z") => Self::Level3(level3::Action::SchemaDerived),
        (DOMConfiguration | DomConfigImpl, "getParameterNames", "()Lorg/w3c/dom/DOMStringList;") => Self::Level3(level3::Action::Names),
        (DOMConfiguration | DomConfigImpl, "getParameter", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Level3(level3::Action::Parameter(0)),
        (DOMConfiguration | DomConfigImpl, "setParameter", "(Ljava/lang/String;Ljava/lang/Object;)V") => Self::Level3(level3::Action::Parameter(1)),
        (DOMConfiguration | DomConfigImpl, "canSetParameter", "(Ljava/lang/String;Ljava/lang/Object;)Z") => Self::Level3(level3::Action::Parameter(2)),
        (DOMStringList | DomConfigImpl, "item", "(I)Ljava/lang/String;") => Self::Level3(level3::Action::Item),
        (DOMStringList | DomConfigImpl, "getLength", "()I") => Self::Level3(level3::Action::Count),
        (DOMStringList | DomConfigImpl, "contains", "(Ljava/lang/String;)Z") => Self::Level3(level3::Action::Contains),
        (DOMLocator, "getLineNumber" | "getColumnNumber" | "getByteOffset" | "getUtf16Offset", "()I") => Self::Extension(extensions::Action::Abstract),
        (DOMLocator, "getRelatedNode", XML_NODE) => Self::Extension(extensions::Action::Abstract),
        (DOMLocator, "getUri", STRING) => Self::Extension(extensions::Action::Abstract),
        (DOMError, "getSeverity", "()S") => Self::Extension(extensions::Action::Abstract),
        (DOMError, "getMessage" | "getType", STRING) => Self::Extension(extensions::Action::Abstract),
        (DOMError, "getRelatedException" | "getRelatedData", "()Ljava/lang/Object;") => Self::Extension(extensions::Action::Abstract),
        (DOMError, "getLocation", "()Lorg/w3c/dom/DOMLocator;") => Self::Extension(extensions::Action::Abstract),
        (DOMErrorHandler, "handleError", "(Lorg/w3c/dom/DOMError;)Z") => Self::Extension(extensions::Action::Abstract),
        (NameList, "getName" | "getNamespaceURI", "(I)Ljava/lang/String;") => Self::Extension(extensions::Action::Abstract),
        (NameList, "getLength", "()I") => Self::Extension(extensions::Action::Abstract),
        (NameList, "contains", "(Ljava/lang/String;)Z") => Self::Extension(extensions::Action::Abstract),
        (NameList, "containsNS", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::Extension(extensions::Action::Abstract),
        (Builder, "newDocument", DOCUMENT) => Self::NewDocument,
        (Document | DocumentImpl, "normalizeDocument", "()V") => Self::Level3(level3::Action::Normalize),
        (Document | DocumentImpl, "getStrictErrorChecking", "()Z") => Self::Int(doc::STRICT_ERROR_CHECKING),
        (Document | DocumentImpl, "setStrictErrorChecking", "(Z)V") => Self::SetStrict,
        (Document | DocumentImpl, "getDocumentElement", XML_ELEMENT) => Self::Select(doc::ROOT, Query::NoName),
        (DOMImplementation | DomProvider, "createDocumentType", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/DocumentType;") => Self::NewDoctype,
        (Document | DocumentImpl, "getDoctype", "()Lorg/w3c/dom/DocumentType;") => Self::Select(doc::XML_DOCTYPE, Query::NoName),
        (Document | DocumentImpl, "createEntityReference", "(Ljava/lang/String;)Lorg/w3c/dom/EntityReference;") => Self::Create(doc::XML_ENTITY_REFERENCE),
        (DocumentTypeImpl, "getOwnerDocument", DOCUMENT) => Self::DoctypeOwner,
        (DocumentType | DocumentTypeImpl, "getName", STRING) => Self::Text(doc::NAME, Query::NoName),
        (DocumentType | DocumentTypeImpl, "getEntities", ATTRIBUTES) => Self::DeclarationMap(EntityMapImpl),
        (DocumentType | DocumentTypeImpl, "getNotations", ATTRIBUTES) => Self::DeclarationMap(NotationMapImpl),
        (DocumentType | DocumentTypeImpl, "getInternalSubset", STRING) => Self::Text(doc::DTD_SUBSET, Query::NoName),
        (DocumentType | DocumentTypeImpl | Entity | EntityImpl | Notation | NotationImpl, "getPublicId", STRING) => Self::Text(doc::DTD_PUBLIC, Query::NoName),
        (DocumentType | DocumentTypeImpl | Entity | EntityImpl | Notation | NotationImpl, "getSystemId", STRING) => Self::Text(doc::DTD_SYSTEM, Query::NoName),
        (Entity | EntityImpl, "getNotationName", STRING) => Self::Text(doc::DTD_NOTATION, Query::NoName),
        (Entity | EntityImpl, "getXmlEncoding", STRING) => Self::Text(doc::DTD_ENCODING, Query::NoName),
        (Entity | EntityImpl, "getXmlVersion", STRING) => Self::Text(doc::DTD_VERSION, Query::NoName),
        (Entity | EntityImpl, "getInputEncoding", STRING) => Self::Text(doc::DTD_INPUT, Query::NoName),
        (EntityMapImpl | NotationMapImpl, "getLength", "()I") => Self::Int(if class == EntityMapImpl {doc::XML_ENTITY} else {doc::XML_NOTATION}),
        (EntityMapImpl | NotationMapImpl, "item", "(I)Lorg/w3c/dom/Node;") => Self::Select(if class == EntityMapImpl {doc::XML_ENTITY} else {doc::XML_NOTATION}, Query::Index),
        (EntityMapImpl | NotationMapImpl, "getNamedItem", "(Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::Select(if class == EntityMapImpl {doc::XML_ENTITY} else {doc::XML_NOTATION}, Query::Name),
        (EntityMapImpl | NotationMapImpl, "getNamedItemNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::Select(if class == EntityMapImpl {doc::XML_ENTITY} else {doc::XML_NOTATION}, Query::Namespace),
        (EntityMapImpl | NotationMapImpl, "setNamedItem" | "setNamedItemNS", NODE_ARG) => Self::ReadOnly,
        (EntityMapImpl | NotationMapImpl, "removeNamedItem", "(Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::ReadOnly,
        (EntityMapImpl | NotationMapImpl, "removeNamedItemNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::ReadOnly,
        (Document | DocumentImpl, "createElement", "(Ljava/lang/String;)Lorg/w3c/dom/Element;") => Self::Create(doc::ELEMENT),
        (Document | DocumentImpl, "createElementNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Element;") => Self::Create(doc::DOM_CREATE_ELEMENT_NS),
        (Document | DocumentImpl, "createAttribute", "(Ljava/lang/String;)Lorg/w3c/dom/Attr;") => Self::Create(doc::XML_ATTRIBUTE),
        (Document | DocumentImpl, "createAttributeNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Attr;") => Self::Create(doc::DOM_CREATE_ATTRIBUTE_NS),
        (Document | DocumentImpl, "getElementById", "(Ljava/lang/String;)Lorg/w3c/dom/Element;") => Self::Select(doc::ELEMENT_BY_ID, Query::Name),
        (Document | DocumentImpl, "importNode", "(Lorg/w3c/dom/Node;Z)Lorg/w3c/dom/Node;") => Self::Copy(true),
        (Document | DocumentImpl, "adoptNode", NODE_ARG) => Self::Adopt,
        (Document | DocumentImpl, "createTextNode", "(Ljava/lang/String;)Lorg/w3c/dom/Text;") => Self::Create(doc::XML_TEXT_NODE),
        (Document | DocumentImpl, "createCDATASection", "(Ljava/lang/String;)Lorg/w3c/dom/CDATASection;") => Self::Create(doc::XML_CDATA),
        (Document | DocumentImpl, "createComment", "(Ljava/lang/String;)Lorg/w3c/dom/Comment;") => Self::Create(doc::XML_COMMENT),
        (Document | DocumentImpl, "createProcessingInstruction", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/ProcessingInstruction;") => Self::Create(doc::XML_INSTRUCTION),
        (Document | DocumentImpl, "createDocumentFragment", "()Lorg/w3c/dom/DocumentFragment;") => Self::Create(doc::XML_FRAGMENT),
        (Document | Element | DocumentImpl | ElementImpl, "getElementsByTagName", "(Ljava/lang/String;)Lorg/w3c/dom/NodeList;") => Self::Select(doc::ELEMENTS, Query::Name),
        (Document | Element | DocumentImpl | ElementImpl, "getElementsByTagNameNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/NodeList;") => Self::Select(doc::ELEMENTS_NS, Query::Namespace),
        (ElementTraversal | ElementImpl, "getFirstElementChild", XML_ELEMENT) => Self::Select(doc::FIRST_ELEMENT_CHILD, Query::NoName),
        (ElementTraversal | ElementImpl, "getLastElementChild", XML_ELEMENT) => Self::Select(doc::LAST_ELEMENT_CHILD, Query::NoName),
        (ElementTraversal | ElementImpl, "getPreviousElementSibling", XML_ELEMENT) => Self::Select(doc::PREVIOUS_ELEMENT_SIBLING, Query::NoName),
        (ElementTraversal | ElementImpl, "getNextElementSibling", XML_ELEMENT) => Self::Select(doc::NEXT_ELEMENT_SIBLING, Query::NoName),
        (ElementTraversal | ElementImpl, "getChildElementCount", "()I") => Self::Int(doc::CHILD_ELEMENT_COUNT),
        (Element | ElementImpl, "getTagName", STRING) => Self::Text(doc::NAME, Query::NoName),
        (Element | ElementImpl, "getAttribute", STRING_ARG) => Self::Text(doc::ATTRIBUTE, Query::Name),
        (Element | ElementImpl, "getAttributeNS", STRING_ARGS) => Self::Text(doc::ATTRIBUTE_NS, Query::Namespace),
        (Element | ElementImpl, "setAttribute", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Set(doc::DOM_SET_ATTRIBUTE),
        (Element | ElementImpl, "setAttributeNS", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V") => Self::Set(doc::DOM_SET_ATTRIBUTE_NS),
        (Element | ElementImpl, "removeAttribute", SET_STRING) => Self::Set(doc::DOM_REMOVE_ATTRIBUTE),
        (Element | ElementImpl, "removeAttributeNS", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Set(doc::DOM_REMOVE_ATTRIBUTE_NS),
        (Element | ElementImpl, "hasAttribute", "(Ljava/lang/String;)Z") => Self::Set(doc::DOM_HAS_ATTRIBUTE),
        (Element | ElementImpl, "hasAttributeNS", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::Set(doc::DOM_HAS_ATTRIBUTE_NS),
        (Element | ElementImpl, "getAttributeNode", "(Ljava/lang/String;)Lorg/w3c/dom/Attr;") => Self::Select(doc::ATTRIBUTE_NODE, Query::Name),
        (Element | ElementImpl, "getAttributeNodeNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Attr;") => Self::Select(doc::ATTRIBUTE_NODE_NS, Query::Namespace),
        (Element | ElementImpl, "setAttributeNode", "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;") => Self::EditAttribute(doc::DOM_ATTACH_ATTRIBUTE, Query::NoName),
        (Element | ElementImpl, "setAttributeNodeNS", "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;") => Self::EditAttribute(doc::DOM_ATTACH_ATTRIBUTE_NS, Query::NoName),
        (Element | ElementImpl, "removeAttributeNode", "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;") => Self::EditAttribute(doc::DOM_DETACH_ATTRIBUTE, Query::NoName),
        (Element | ElementImpl, "setIdAttribute", "(Ljava/lang/String;Z)V") => Self::EditAttribute(doc::DOM_MARK_ID, Query::Name),
        (Element | ElementImpl, "setIdAttributeNS", "(Ljava/lang/String;Ljava/lang/String;Z)V") => Self::EditAttribute(doc::DOM_MARK_ID_NS, Query::Namespace),
        (Element | ElementImpl, "setIdAttributeNode", "(Lorg/w3c/dom/Attr;Z)V") => Self::EditAttribute(doc::DOM_MARK_ID_NODE, Query::NoName),
        (Attr | AttrImpl, "getName", STRING) => Self::Text(doc::NAME, Query::NoName),
        (Attr | AttrImpl, "getValue", STRING) => Self::Text(doc::NODE_VALUE, Query::NoName),
        (Attr | AttrImpl, "setValue", SET_STRING) => Self::Set(doc::DOM_SET_NODE_VALUE),
        (Attr | AttrImpl, "getOwnerElement", XML_ELEMENT) => Self::Select(doc::ATTRIBUTE_OWNER, Query::NoName),
        (Attr | AttrImpl, "getSpecified", "()Z") => Self::Int(doc::ATTRIBUTE_SPECIFIED),
        (Attr | AttrImpl, "isId", "()Z") => Self::Int(doc::ATTRIBUTE_IS_ID),
        (AttrImpl, "getChildNodes", NODES) => Self::AttrChildren,
        (AttrImpl, "getLength", "()I") => Self::Int(doc::ATTRIBUTE_CHILD_COUNT),
        (AttrImpl, "item", "(I)Lorg/w3c/dom/Node;") => Self::Select(doc::ATTRIBUTE_CHILD_ITEM, Query::Index),
        (NamedNodeMap | AttributeMapImpl, "getLength", "()I") => Self::Int(doc::ATTRIBUTE_COUNT),
        (NamedNodeMap | AttributeMapImpl, "item", "(I)Lorg/w3c/dom/Node;") => Self::Select(doc::ATTRIBUTE_ITEM, Query::Index),
        (NamedNodeMap | AttributeMapImpl, "getNamedItem", "(Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::Select(doc::ATTRIBUTE_NODE, Query::Name),
        (NamedNodeMap | AttributeMapImpl, "getNamedItemNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::Select(doc::ATTRIBUTE_NODE_NS, Query::Namespace),
        (NamedNodeMap | AttributeMapImpl, "setNamedItem", NODE_ARG) => Self::EditAttribute(doc::DOM_ATTACH_ATTRIBUTE, Query::NoName),
        (NamedNodeMap | AttributeMapImpl, "setNamedItemNS", NODE_ARG) => Self::EditAttribute(doc::DOM_ATTACH_ATTRIBUTE_NS, Query::NoName),
        (NamedNodeMap | AttributeMapImpl, "removeNamedItem", "(Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::EditAttribute(doc::DOM_REMOVE_NAMED_ITEM, Query::Name),
        (NamedNodeMap | AttributeMapImpl, "removeNamedItemNS", "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Node;") => Self::EditAttribute(doc::DOM_REMOVE_NAMED_ITEM_NS, Query::Namespace),
        (Node | NodeImpl, "getBaseURI", STRING) => Self::Text(doc::DOM_BASE_URI, Query::NoName),
        (Node | NodeImpl, "getNodeName", STRING) => Self::Text(doc::NAME, Query::NoName),
        (Node | NodeImpl, "getLocalName", STRING) => Self::Text(doc::LOCAL_NAME, Query::NoName),
        (Node | NodeImpl, "lookupNamespaceURI", STRING_ARG) => Self::Text(doc::LOOKUP_NAMESPACE, Query::Name),
        (Node | NodeImpl, "lookupPrefix", STRING_ARG) => Self::Text(doc::LOOKUP_PREFIX, Query::Name),
        (Node | NodeImpl, "isDefaultNamespace", "(Ljava/lang/String;)Z") => Self::Set(doc::DOM_IS_DEFAULT_NAMESPACE),
        (Node | NodeImpl, "setPrefix", SET_STRING) => Self::Set(doc::DOM_SET_PREFIX),
        (Node | NodeImpl, "getPrefix", STRING) => Self::Text(doc::PREFIX, Query::NoName),
        (Node | NodeImpl, "getNamespaceURI", STRING) => Self::Text(doc::NAMESPACE, Query::NoName),
        (Node | NodeImpl, "getTextContent", STRING) => Self::Text(doc::TEXT, Query::NoName),
        (Node | NodeImpl, "getNodeValue", STRING) => Self::Text(doc::NODE_VALUE, Query::NoName),
        (Node | NodeImpl, "setTextContent", SET_STRING) => Self::Set(doc::DOM_SET_TEXT),
        (Node | NodeImpl, "setNodeValue", SET_STRING) => Self::Set(doc::DOM_SET_NODE_VALUE),
        (Node | NodeImpl, "normalize", "()V") => Self::Normalize,
        (Node | NodeImpl, "getFirstChild", XML_NODE) => Self::Select(doc::FIRST_CHILD, Query::NoName),
        (Node | NodeImpl, "getLastChild", XML_NODE) => Self::Select(doc::LAST_CHILD, Query::NoName),
        (Node | NodeImpl, "getPreviousSibling", XML_NODE) => Self::Select(doc::PREVIOUS_SIBLING, Query::NoName),
        (Node | NodeImpl, "getNextSibling", XML_NODE) => Self::Select(doc::NEXT_SIBLING, Query::NoName),
        (Node | NodeImpl, "getParentNode", XML_NODE) => Self::Select(doc::PARENT, Query::NoName),
        (Node | NodeImpl, "getChildNodes", NODES) => Self::Select(doc::CHILDREN, Query::NoName),
        (Node | NodeImpl, "getAttributes", ATTRIBUTES) => Self::AttributeMap,
        (Node | NodeImpl, "getOwnerDocument", DOCUMENT) => Self::Owner,
        (Node | NodeImpl, "compareDocumentPosition", "(Lorg/w3c/dom/Node;)S") => Self::Compare(true),
        (Node | NodeImpl, "isEqualNode", "(Lorg/w3c/dom/Node;)Z") => Self::Compare(false),
        (Node | NodeImpl, "isSameNode", "(Lorg/w3c/dom/Node;)Z") => Self::Same,
        (Node | NodeImpl, "cloneNode", "(Z)Lorg/w3c/dom/Node;") => Self::Copy(false),
        (Node | NodeImpl, "hasChildNodes", "()Z") => Self::Int(doc::HAS_CHILDREN),
        (Node | NodeImpl, "hasAttributes", "()Z") => Self::Int(doc::HAS_ATTRIBUTES),
        (Node | NodeImpl, "getNodeType", "()S") => Self::Int(doc::NODE_TYPE),
        (Node | NodeImpl, "appendChild", NODE_ARG) => Self::Mutate(doc::DOM_APPEND),
        (Node | NodeImpl, "insertBefore", NODE_ARGS) => Self::Mutate(doc::DOM_INSERT),
        (Node | NodeImpl, "replaceChild", NODE_ARGS) => Self::Mutate(doc::DOM_REPLACE),
        (Node | NodeImpl, "removeChild", NODE_ARG) => Self::Mutate(doc::DOM_REMOVE),
        (NodeList | NodeListImpl, "getLength", "()I") => Self::Int(doc::SIZE),
        (NodeList | NodeListImpl, "item", "(I)Lorg/w3c/dom/Node;") => Self::Select(doc::ITEM, Query::Index),
        (CharacterData | CharacterDataImpl, "getLength", "()I") => Self::Int(doc::CHARACTER_LENGTH),
        (CharacterData | CharacterDataImpl, "substringData", "(II)Ljava/lang/String;") => Self::Characters(doc::DOM_SUBSTRING),
        (CharacterData | CharacterDataImpl, "appendData", SET_STRING) => Self::Characters(doc::DOM_APPEND_DATA),
        (CharacterData | CharacterDataImpl, "insertData", "(ILjava/lang/String;)V") => Self::Characters(doc::DOM_INSERT_DATA),
        (CharacterData | CharacterDataImpl, "deleteData", "(II)V") => Self::Characters(doc::DOM_DELETE_DATA),
        (CharacterData | CharacterDataImpl, "replaceData", "(IILjava/lang/String;)V") => Self::Characters(doc::DOM_REPLACE_DATA),
        (Text | TextImpl, "getWholeText", STRING) => Self::Text(doc::WHOLE_TEXT, Query::NoName),
        (Text | TextImpl, "replaceWholeText", "(Ljava/lang/String;)Lorg/w3c/dom/Text;") => Self::Set(doc::DOM_REPLACE_WHOLE),
        (Text | TextImpl, "isElementContentWhitespace", "()Z") => Self::Int(doc::ELEMENT_CONTENT_WHITESPACE),
        (Text | TextImpl, "splitText", "(I)Lorg/w3c/dom/Text;") => Self::Characters(doc::DOM_SPLIT_TEXT),
        (CharacterData | CharacterDataImpl | ProcessingInstruction | ProcessingInstructionImpl, "getData", STRING) => Self::Text(doc::NODE_VALUE, Query::NoName),
        (CharacterData | CharacterDataImpl | ProcessingInstruction | ProcessingInstructionImpl, "setData", SET_STRING) => Self::Set(doc::DOM_SET_NODE_VALUE),
        (ProcessingInstruction | ProcessingInstructionImpl, "getTarget", STRING) => Self::Text(doc::NAME, Query::NoName),
        (LSException, "<init>", "(SLjava/lang/String;)V") => Self::Exception,
        (RangeException, "<init>", "(SLjava/lang/String;)V") => Self::Exception,
        (Document | DocumentImpl, "getImplementation", "()Lorg/w3c/dom/DOMImplementation;") => Self::Extension(extensions::Action::Provider),
        (Builder, "getDOMImplementation", "()Lorg/w3c/dom/DOMImplementation;") => Self::Extension(extensions::Action::Provider),
        (DOMImplementationLS | DomProvider, "createLSInput", "()Lorg/w3c/dom/ls/LSInput;") => Self::Extension(extensions::Action::New(InputImpl)),
        (LSInput | InputImpl, "getCharacterStream", "()Ljava/io/Reader;") => Self::Extension(extensions::Action::Get(0)),
        (LSInput | InputImpl, "setCharacterStream", "(Ljava/io/Reader;)V") => Self::Extension(extensions::Action::Set(0)),
        (LSInput | InputImpl, "getByteStream", "()Ljava/io/InputStream;") => Self::Extension(extensions::Action::Get(1)),
        (LSInput | InputImpl, "setByteStream", "(Ljava/io/InputStream;)V") => Self::Extension(extensions::Action::Set(1)),
        (LSInput | InputImpl, "getStringData", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(2)),
        (LSInput | InputImpl, "setStringData", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(2)),
        (LSInput | InputImpl, "getSystemId", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(3)),
        (LSInput | InputImpl, "setSystemId", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(3)),
        (LSInput | InputImpl, "getPublicId", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(4)),
        (LSInput | InputImpl, "setPublicId", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(4)),
        (LSInput | InputImpl, "getBaseURI", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(5)),
        (LSInput | InputImpl, "setBaseURI", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(5)),
        (LSInput | InputImpl, "getEncoding", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(6)),
        (LSInput | InputImpl, "setEncoding", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(6)),
        (LSInput | InputImpl, "getCertifiedText", "()Z") => Self::Extension(extensions::Action::Get(7)),
        (LSInput | InputImpl, "setCertifiedText", "(Z)V") => Self::Extension(extensions::Action::Set(7)),
        (DOMImplementationLS | DomProvider, "createLSOutput", "()Lorg/w3c/dom/ls/LSOutput;") => Self::Extension(extensions::Action::New(OutputImpl)),
        (LSOutput | OutputImpl, "getCharacterStream", "()Ljava/io/Writer;") => Self::Extension(extensions::Action::Get(0)),
        (LSOutput | OutputImpl, "setCharacterStream", "(Ljava/io/Writer;)V") => Self::Extension(extensions::Action::Set(0)),
        (LSOutput | OutputImpl, "getByteStream", "()Ljava/io/OutputStream;") => Self::Extension(extensions::Action::Get(1)),
        (LSOutput | OutputImpl, "setByteStream", "(Ljava/io/OutputStream;)V") => Self::Extension(extensions::Action::Set(1)),
        (LSOutput | OutputImpl, "getSystemId", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(2)),
        (LSOutput | OutputImpl, "setSystemId", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(2)),
        (LSOutput | OutputImpl, "getEncoding", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(3)),
        (LSOutput | OutputImpl, "setEncoding", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(3)),
        (DocumentView, "getDefaultView", "()Lorg/w3c/dom/views/AbstractView;") => Self::Extension(extensions::Action::Abstract),
        (AbstractView, "getDocument", "()Lorg/w3c/dom/views/DocumentView;") => Self::Extension(extensions::Action::Abstract),
        (NodeFilter, "acceptNode", "(Lorg/w3c/dom/Node;)S") => Self::Extension(extensions::Action::Abstract),
        (DocumentTraversal | DocumentImpl, "createTreeWalker", "(Lorg/w3c/dom/Node;ILorg/w3c/dom/traversal/NodeFilter;Z)Lorg/w3c/dom/traversal/TreeWalker;") => Self::Extension(extensions::Action::Cursor(WalkerImpl)),
        (DocumentTraversal | DocumentImpl, "createNodeIterator", "(Lorg/w3c/dom/Node;ILorg/w3c/dom/traversal/NodeFilter;Z)Lorg/w3c/dom/traversal/NodeIterator;") => Self::Extension(extensions::Action::Cursor(IteratorImpl)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "getRoot", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Get(0)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "getWhatToShow", "()I") => Self::Extension(extensions::Action::Get(1)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "getFilter", "()Lorg/w3c/dom/traversal/NodeFilter;") => Self::Extension(extensions::Action::Get(2)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "getExpandEntityReferences", "()Z") => Self::Extension(extensions::Action::Get(3)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "nextNode", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(NextNode)),
        (NodeIterator | TreeWalker | WalkerImpl | IteratorImpl, "previousNode", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(PreviousNode)),
        (TreeWalker | WalkerImpl, "getCurrentNode", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Get(4)),
        (TreeWalker | WalkerImpl, "setCurrentNode", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Current),
        (TreeWalker | WalkerImpl, "parentNode", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(ParentNode)),
        (TreeWalker | WalkerImpl, "firstChild", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(FirstChild)),
        (TreeWalker | WalkerImpl, "lastChild", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(LastChild)),
        (TreeWalker | WalkerImpl, "nextSibling", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(NextSibling)),
        (TreeWalker | WalkerImpl, "previousSibling", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Move(PreviousSibling)),
        (NodeIterator | IteratorImpl, "detach", "()V") => Self::Extension(extensions::Action::Detach(6)),
        (DocumentRange | DocumentImpl, "createRange", "()Lorg/w3c/dom/ranges/Range;") => Self::Extension(extensions::Action::CreateRange),
        (Range | RangeImpl, "getStartContainer", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Get(1)),
        (Range | RangeImpl, "getStartOffset", "()I") => Self::Extension(extensions::Action::Get(2)),
        (Range | RangeImpl, "getEndContainer", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Get(3)),
        (Range | RangeImpl, "getEndOffset", "()I") => Self::Extension(extensions::Action::Get(4)),
        (Range | RangeImpl, "getCollapsed", "()Z") => Self::Extension(extensions::Action::Collapsed),
        (Range | RangeImpl, "collapse", "(Z)V") => Self::Extension(extensions::Action::Collapse),
        (Range | RangeImpl, "cloneRange", "()Lorg/w3c/dom/ranges/Range;") => Self::Extension(extensions::Action::Clone),
        (Range | RangeImpl, "detach", "()V") => Self::Extension(extensions::Action::Detach(5)),
        (Range | RangeImpl, "selectNodeContents", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Contents),
        (Range | RangeImpl, "getCommonAncestorContainer", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Ancestor),
        (Range | RangeImpl, "setStart", "(Lorg/w3c/dom/Node;I)V") => Self::Extension(extensions::Action::Boundary(true)),
        (Range | RangeImpl, "setEnd", "(Lorg/w3c/dom/Node;I)V") => Self::Extension(extensions::Action::Boundary(false)),
        (Range | RangeImpl, "toString", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Text),
        (DOMImplementationRegistry, "newInstance", "()Lorg/w3c/dom/bootstrap/DOMImplementationRegistry;") => Self::Extension(extensions::Action::New(DOMImplementationRegistry)),
        (DOMImplementationRegistry | DOMImplementationSource, "getDOMImplementation", "(Ljava/lang/String;)Lorg/w3c/dom/DOMImplementation;") => Self::Extension(extensions::Action::Registry(false)),
        (DOMImplementationRegistry | DOMImplementationSource, "getDOMImplementationList", "(Ljava/lang/String;)Lorg/w3c/dom/DOMImplementationList;") => Self::Extension(extensions::Action::Registry(true)),
        (DOMImplementationRegistry, "addSource", "(Lorg/w3c/dom/DOMImplementationSource;)V") => Self::Extension(extensions::Action::AddSource),
        (DOMImplementationList | ProviderList, "getLength", "()I") => Self::Extension(extensions::Action::List(false)),
        (DOMImplementationList | ProviderList, "item", "(I)Lorg/w3c/dom/DOMImplementation;") => Self::Extension(extensions::Action::List(true)),
        (DOMImplementation | DomProvider, "hasFeature", "(Ljava/lang/String;Ljava/lang/String;)Z") => Self::Extension(extensions::Action::Feature(false)),
        (DOMImplementation | DomProvider, "getFeature", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;") => Self::Extension(extensions::Action::Feature(true)),
        (DocumentEvent | DocumentImpl, "createEvent", "(Ljava/lang/String;)Lorg/w3c/dom/events/Event;") => Self::Extension(extensions::Action::MakeEvent),
        (EventListener, "handleEvent", "(Lorg/w3c/dom/events/Event;)V") => Self::Extension(extensions::Action::Abstract),
        (EventTarget | NodeImpl, "addEventListener", "(Ljava/lang/String;Lorg/w3c/dom/events/EventListener;Z)V") => Self::Extension(extensions::Action::Listen(true)),
        (EventTarget | NodeImpl, "removeEventListener", "(Ljava/lang/String;Lorg/w3c/dom/events/EventListener;Z)V") => Self::Extension(extensions::Action::Listen(false)),
        (EventTarget | NodeImpl, "dispatchEvent", "(Lorg/w3c/dom/events/Event;)Z") => Self::Extension(extensions::Action::Dispatch),
        (Event | EventImpl, "getType", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(0)),
        (Event | EventImpl, "getTarget", "()Lorg/w3c/dom/events/EventTarget;") => Self::Extension(extensions::Action::Get(1)),
        (Event | EventImpl, "getCurrentTarget", "()Lorg/w3c/dom/events/EventTarget;") => Self::Extension(extensions::Action::Get(2)),
        (Event | EventImpl, "getEventPhase", "()S") => Self::Extension(extensions::Action::Get(3)),
        (Event | EventImpl, "getBubbles", "()Z") => Self::Extension(extensions::Action::Get(4)),
        (Event | EventImpl, "getCancelable", "()Z") => Self::Extension(extensions::Action::Get(5)),
        (Event | EventImpl, "getTimeStamp", "()J") => Self::Extension(extensions::Action::Get(6)),
        (MutationEvent | MutationImpl, "getRelatedNode", "()Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::Get(10)),
        (MutationEvent | MutationImpl, "getPrevValue", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(11)),
        (MutationEvent | MutationImpl, "getNewValue", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(12)),
        (MutationEvent | MutationImpl, "getAttrName", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(13)),
        (MutationEvent | MutationImpl, "getAttrChange", "()S") => Self::Extension(extensions::Action::Get(14)),
        (Event | EventImpl, "initEvent", "(Ljava/lang/String;ZZ)V") => Self::Extension(extensions::Action::Init(false)),
        (MutationEvent | MutationImpl, "initMutationEvent", "(Ljava/lang/String;ZZLorg/w3c/dom/Node;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;S)V") => Self::Extension(extensions::Action::Init(true)),
        (Event | EventImpl, "stopPropagation", "()V") => Self::Extension(extensions::Action::Stop(7)),
        (Event | EventImpl, "preventDefault", "()V") => Self::Extension(extensions::Action::Stop(8)),
        (UIEvent, "getView", "()Lorg/w3c/dom/views/AbstractView;") => Self::Extension(extensions::Action::Abstract),
        (UIEvent, "getDetail", "()I") => Self::Extension(extensions::Action::Abstract),
        (UIEvent, "initUIEvent", "(Ljava/lang/String;ZZLorg/w3c/dom/views/AbstractView;I)V") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getScreenX", "()I") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getScreenY", "()I") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getClientX", "()I") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getClientY", "()I") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getCtrlKey", "()Z") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getAltKey", "()Z") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getShiftKey", "()Z") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getMetaKey", "()Z") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getButton", "()S") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "getRelatedTarget", "()Lorg/w3c/dom/events/EventTarget;") => Self::Extension(extensions::Action::Abstract),
        (MouseEvent, "initMouseEvent", "(Ljava/lang/String;ZZLorg/w3c/dom/views/AbstractView;IIIIIZZZZSLorg/w3c/dom/events/EventTarget;)V") => Self::Extension(extensions::Action::Abstract),
        (EventException, "<init>", "(SLjava/lang/String;)V") => Self::Exception,
        (DOMImplementationLS | DomProvider, "createLSParser", "(SLjava/lang/String;)Lorg/w3c/dom/ls/LSParser;") => Self::Extension(extensions::Action::Parser),
        (DOMImplementationLS | DomProvider, "createLSSerializer", "()Lorg/w3c/dom/ls/LSSerializer;") => Self::Extension(extensions::Action::New(SerializerLSImpl)),
        (LSParser | ParserLSImpl | LSSerializer | SerializerLSImpl, "getDomConfig", "()Lorg/w3c/dom/DOMConfiguration;") => Self::Extension(extensions::Action::LSConfig),
        (LSParser | ParserLSImpl, "getFilter", "()Lorg/w3c/dom/ls/LSParserFilter;") => Self::Extension(extensions::Action::Get(0)),
        (LSParser | ParserLSImpl, "setFilter", "(Lorg/w3c/dom/ls/LSParserFilter;)V") => Self::Extension(extensions::Action::Set(0)),
        (LSSerializer | SerializerLSImpl, "getFilter", "()Lorg/w3c/dom/ls/LSSerializerFilter;") => Self::Extension(extensions::Action::Get(1)),
        (LSSerializer | SerializerLSImpl, "setFilter", "(Lorg/w3c/dom/ls/LSSerializerFilter;)V") => Self::Extension(extensions::Action::Set(1)),
        (LSParser | ParserLSImpl, "abort", "()V") => Self::Extension(extensions::Action::Abort),
        (LSParser | ParserLSImpl, "parseURI", "(Ljava/lang/String;)Lorg/w3c/dom/Document;") => Self::Extension(extensions::Action::Uri(false)),
        (LSParser | ParserLSImpl, "parseWithContext", "(Lorg/w3c/dom/ls/LSInput;Lorg/w3c/dom/Node;S)Lorg/w3c/dom/Node;") => Self::Extension(extensions::Action::ParseContext),
        (LSSerializer | SerializerLSImpl, "writeToURI", "(Lorg/w3c/dom/Node;Ljava/lang/String;)Z") => Self::Extension(extensions::Action::Uri(true)),
        (LSParser | ParserLSImpl, "parse", "(Lorg/w3c/dom/ls/LSInput;)Lorg/w3c/dom/Document;") => Self::Extension(extensions::Action::Parse),
        (LSParser | ParserLSImpl, "getAsync", "()Z") => Self::Extension(extensions::Action::Sync),
        (LSParser | ParserLSImpl, "getBusy", "()Z") => Self::Extension(extensions::Action::Get(1)),
        (LSSerializer | SerializerLSImpl, "writeToString", "(Lorg/w3c/dom/Node;)Ljava/lang/String;") => Self::Extension(extensions::Action::Serialize),
        (LSSerializer | SerializerLSImpl, "getNewLine", "()Ljava/lang/String;") => Self::Extension(extensions::Action::Get(0)),
        (LSSerializer | SerializerLSImpl, "setNewLine", "(Ljava/lang/String;)V") => Self::Extension(extensions::Action::Set(0)),
        (LSParserFilter, "getWhatToShow", "()I") => Self::Extension(extensions::Action::Abstract),
        (LSSerializerFilter, "getWhatToShow", "()I") => Self::Extension(extensions::Action::Abstract),
        (LSParserFilter, "acceptNode", "(Lorg/w3c/dom/Node;)S") => Self::Extension(extensions::Action::Abstract),
        (LSParserFilter, "startElement", "(Lorg/w3c/dom/Element;)S") => Self::Extension(extensions::Action::Abstract),
        (DOMImplementation | DomProvider, "createDocument", "(Ljava/lang/String;Ljava/lang/String;Lorg/w3c/dom/DocumentType;)Lorg/w3c/dom/Document;") => Self::Extension(extensions::Action::Document),
        (Range | RangeImpl, "selectNode", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Around(0)),
        (Range | RangeImpl, "setStartBefore", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Around(1)),
        (Range | RangeImpl, "setStartAfter", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Around(2)),
        (Range | RangeImpl, "setEndBefore", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Around(3)),
        (Range | RangeImpl, "compareBoundaryPoints", "(SLorg/w3c/dom/ranges/Range;)S") => Self::Extension(extensions::Action::ComparePoints),
        (Range | RangeImpl, "deleteContents", "()V") => Self::Extension(extensions::Action::Edit(doc::RANGE_DELETE)),
        (Range | RangeImpl, "extractContents", "()Lorg/w3c/dom/DocumentFragment;") => Self::Extension(extensions::Action::Edit(doc::RANGE_EXTRACT)),
        (Range | RangeImpl, "cloneContents", "()Lorg/w3c/dom/DocumentFragment;") => Self::Extension(extensions::Action::Edit(doc::RANGE_CLONE)),
        (Range | RangeImpl, "insertNode", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Edit(doc::RANGE_INSERT)),
        (Range | RangeImpl, "surroundContents", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Edit(doc::RANGE_SURROUND)),
        (Range | RangeImpl, "setEndAfter", "(Lorg/w3c/dom/Node;)V") => Self::Extension(extensions::Action::Around(4)),
        (LSLoadEvent | LSProgressEvent, "getInput", "()Lorg/w3c/dom/ls/LSInput;") => Self::Extension(extensions::Action::Abstract),
        (LSLoadEvent, "getNewDocument", DOCUMENT) => Self::Extension(extensions::Action::Abstract),
        (LSProgressEvent, "getPosition", "()I") => Self::Extension(extensions::Action::Abstract),
        (LSProgressEvent, "getTotalSize", "()I") => Self::Extension(extensions::Action::Abstract),
        (LSResourceResolver, "resolveResource", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/ls/LSInput;") => Self::Extension(extensions::Action::Abstract),
        (LSSerializer | SerializerLSImpl, "write", "(Lorg/w3c/dom/Node;Lorg/w3c/dom/ls/LSOutput;)Z") => Self::Extension(extensions::Action::Write),
        (DomException, "<init>", "(SLjava/lang/String;)V") => Self::Exception,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::Extension(action) => return action.emit(class, owner, linker, code),
            Self::Level3(action) => return action.emit(class, linker, code),
            Self::ReadOnly => throw_dom([W::I32Const(7)], linker, code),
            Self::DeclarationMap(map) => {
                let slot = if map == EntityMapImpl { 5 } else { 6 };
                locals.push(PAYLOAD);
                field(class, slot, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty),
                    W::LocalGet(0), cast(class)]);
                native(class, 0, code);
                code.extend([W::LocalGet(0), W::StructNew(instance(map, linker)), W::LocalTee(1),
                    W::StructSet {struct_type_index: class, field_index: slot}, W::End, W::LocalGet(1)]);
            }
            Self::DoctypeOwner => {
                native(class,0,code);
                code.extend([W::I32Const(doc::DTD_ATTACHED),W::Call(linker.import(Import::DocumentInt)),W::If(BlockType::Result(PAYLOAD))]);
                field(class,doc::DOM_OWNER_FIELD as u32,0,code);
                code.extend([W::Else,NULL,W::End]);
            }
            Self::NewDoctype => {
                locals.extend([PAYLOAD, ValType::I32,ValType::I32]);
                nonnull(1,linker,code);
                code.push(W::Call(linker.import(Import::DomNew)));
                new_document(linker,code)?;
                code.push(W::LocalSet(4));
                native(instance(DocumentImpl,linker),4,code);
                for arg in 1..=3 {string_chars(arg,arg!=1,linker,code)?;}
                code.extend([W::Call(linker.import(Import::DomDocumentType)), W::LocalSet(6),W::LocalTee(5),W::If(BlockType::Empty)]);
                throw_dom([W::LocalGet(5)],linker,code);
                code.extend([W::End,W::I32Const(doc::XML_DOCTYPE),W::LocalGet(6),W::LocalGet(4),W::Call(linker.dom_node())]);
            }
            Self::NewDocument => {
                code.push(W::Call(linker.import(Import::DomNew)));
                new_document(linker, code)?;
            }
            Self::Create(kind) => {
                let ns = matches!(
                    kind,
                    doc::DOM_CREATE_ELEMENT_NS | doc::DOM_CREATE_ATTRIBUTE_NS
                );
                let instruction = kind == doc::XML_INSTRUCTION;
                let fragment = kind == doc::XML_FRAGMENT;
                let error = if ns || instruction {
                    3
                } else if fragment {
                    1
                } else {
                    2
                };
                locals.extend([ValType::I32; 2]);
                native(class, 0, code);
                code.push(W::I32Const(kind));
                if fragment {
                    code.push(NULL_CHARS.clone());
                } else if matches!(kind, doc::ELEMENT | doc::XML_ATTRIBUTE | doc::XML_ENTITY_REFERENCE) || ns || instruction {
                    let name = if ns { 2 } else { 1 };
                    nonnull(name, linker, code);
                    string_chars(name, false, linker, code)?;
                } else {
                    string_chars(1, true, linker, code)?;
                }
                if ns {
                    string_chars(1, true, linker, code)?;
                } else if instruction {
                    string_chars(2, true, linker, code)?;
                } else {
                    code.push(NULL_CHARS.clone());
                }
                code.extend([
                    W::Call(linker.import(Import::DomCreate)),
                    W::LocalSet(error + 1),
                    W::LocalTee(error),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::LocalGet(error)], linker, code);
                code.extend([
                    W::End,
                    W::I32Const(match kind {
                        doc::DOM_CREATE_ELEMENT_NS => doc::ELEMENT,
                        doc::DOM_CREATE_ATTRIBUTE_NS => doc::XML_ATTRIBUTE,
                        _ => kind,
                    }),
                    W::LocalGet(error + 1),
                    W::LocalGet(0),
                    W::Call(linker.dom_node()),
                ]);
            }
            Self::Select(op, query) => {
                let kind = query.locals();
                locals.extend([ValType::I32, ValType::I32, EXTERN]);
                if matches!(op, doc::ROOT | doc::XML_DOCTYPE) {
                    // CoreDocumentImpl updates its cached document element
                    // and doctype only after the final subtree notification.
                    let expected = if op == doc::ROOT { ElementImpl } else { DocumentTypeImpl };
                    field(class, REPLACED_CHILD, 0, code);
                    code.extend([
                        W::RefTestNonNull(HeapType::Concrete(instance(expected, linker))),
                        W::If(BlockType::Empty),
                    ]);
                    field(class, REPLACED_CHILD, 0, code);
                    code.extend([W::Return, W::End]);
                }
                if op == doc::ATTRIBUTE_ITEM {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    native(class, 0, code);
                    code.extend([
                        W::I32Const(doc::ATTRIBUTE_MAP_ALLOCATED),
                        W::Call(linker.import(Import::DocumentInt)),
                        W::If(BlockType::Empty),
                    ]);
                    super::throw(Builtin::IndexOutOfBoundsException, linker, code);
                    code.extend([W::End, W::End]);
                }
                native(class, 0, code);
                code.push(W::I32Const(op));
                query.arguments(linker, code)?;
                code.push(if matches!(query, Query::Index) {
                    W::LocalGet(1)
                } else {
                    W::I32Const(0)
                });
                code.extend([
                    W::Call(linker.import(Import::DomSelect)),
                    W::LocalSet(kind + 2),
                    W::LocalSet(kind + 1),
                    W::LocalTee(kind),
                    W::I32Const(doc::NODE_LIST),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(kind + 2),
                ]);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(NodeListImpl, linker)),
                    W::Else,
                ]);
                code.extend([W::LocalGet(kind), W::LocalGet(kind + 1)]);
                owner_document(class, owner, linker, code);
                code.extend([W::Call(linker.dom_node()), W::End]);
            }
            Self::Text(op, query) => {
                let result = query.locals();
                locals.push(PAYLOAD);
                native(class, 0, code);
                code.push(W::I32Const(op));
                query.arguments(linker, code)?;
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::DomText)),
                    W::LocalTee(result),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    NULL.clone(),
                    W::Else,
                    W::LocalGet(result),
                    W::StructNew(string),
                    W::End,
                ]);
            }
            Self::Int(op) => {
                native(class, 0, code);
                code.extend([W::I32Const(op), W::Call(linker.import(Import::DocumentInt))]);
            }
            Self::Compare(position) => {
                nonnull(1, linker, code);
                if !position {
                    let base = linker.classes.load_builtin(Builtin::Document(NodeImpl));
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(base)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                native(class, 0, code);
                checked_node(1, doc::DOM_NOT_SUPPORTED_ERR, linker, code);
                code.extend([
                    W::I32Const(i32::from(position)),
                    W::Call(linker.import(Import::DomCompare)),
                ]);
            }
            Self::AttributeMap => {
                locals.push(PAYLOAD);
                let element = instance(ElementImpl, linker);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(element)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    NULL.clone(),
                    W::Return,
                    W::End,
                ]);
                field(element, 2, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(element),
                ]);
                native(element, 0, code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(AttributeMapImpl, linker)),
                    W::LocalTee(1),
                    W::StructSet {
                        struct_type_index: element,
                        field_index: 2,
                    },
                    W::End,
                    W::LocalGet(1),
                ]);
            }
            Self::EditAttribute(op, query) => {
                let mark = matches!(
                    op,
                    doc::DOM_MARK_ID | doc::DOM_MARK_ID_NS | doc::DOM_MARK_ID_NODE
                );
                let by_node = matches!(query, Query::NoName);
                let argument_end = if by_node { 2 } else { query.locals() };
                let status = argument_end + u32::from(mark);
                locals.extend([ValType::I32; 2]);
                native(class, 0, code);
                code.push(W::I32Const(op));
                if by_node {
                    nonnull(1, linker, code);
                    checked_node(
                        1,
                        if matches!(op, doc::DOM_ATTACH_ATTRIBUTE | doc::DOM_ATTACH_ATTRIBUTE_NS) {
                            doc::DOM_WRONG_DOCUMENT_ERR
                        } else {
                            doc::DOM_NOT_FOUND_ERR
                        },
                        linker,
                        code,
                    );
                } else {
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                }
                query.arguments(linker, code)?;
                code.extend([
                    if mark {
                        W::LocalGet(argument_end)
                    } else {
                        W::I32Const(0)
                    },
                    W::Call(linker.import(Import::DomAttribute)),
                    W::LocalSet(status + 1),
                    W::LocalTee(status),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::LocalGet(status)], linker, code);
                code.push(W::End);
                if !mark {
                    code.extend([
                        W::I32Const(doc::XML_ATTRIBUTE),
                        W::I32Const(0),
                        W::LocalGet(status + 1),
                        W::Select,
                        W::LocalGet(status + 1),
                    ]);
                    owner_document(class, owner, linker, code);
                    code.push(W::Call(linker.dom_node()));
                    let previous = status + 2;
                    locals.push(PAYLOAD);
                    code.push(W::LocalSet(previous));
                    Mutation::new(previous + 1).attribute_node(op, owner, previous, &mut locals, linker, code)?;
                    code.push(W::LocalGet(previous));
                }
            }
            Self::AttrChildren => code.push(W::LocalGet(0)),
            Self::Copy(importing) => {
                let status = if importing { 3 } else { 2 };
                locals.extend([ValType::I32, ValType::I32, ValType::I32, EXTERN]);
                if importing {
                    nonnull(1, linker, code);
                    checked_node(1, doc::DOM_NOT_SUPPORTED_ERR, linker, code);
                    native(class, 0, code);
                } else {
                    native(class, 0, code);
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                }
                code.extend([
                    W::LocalGet(status - 1),
                    W::Call(linker.import(Import::DomCopyStart)),
                    W::LocalSet(status + 6),
                    W::LocalSet(status + 3),
                    W::LocalSet(status + 2),
                    W::LocalSet(status + 1),
                    W::LocalTee(status),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::LocalGet(status)], linker, code);
                code.extend([W::End, W::LocalGet(status + 1), W::LocalGet(status + 2)]);
                code.extend([
                    W::LocalGet(status + 3),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                owner_document(class, owner, linker, code);
                code.extend([W::Else, W::LocalGet(status + 3)]);
                new_document(linker, code)?;
                code.extend([W::End, W::Call(linker.dom_node()), W::LocalSet(status + 4)]);
                locals.extend([PAYLOAD, PAYLOAD]);
                locals.extend(level3::copy_notifications(status, importing, linker, code)?);
                code.push(W::LocalGet(status + 4));
            }
            Self::Adopt => {
                let base = linker.classes.load_builtin(Builtin::Document(NodeImpl));
                locals.push(ValType::I32);
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(base)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    NULL.clone(),
                    W::Return,
                    W::End,
                ]);
                locals.extend([PAYLOAD, PAYLOAD]);
                level3::detach_for_adoption(3, linker, code)?;
                field(base, doc::DOM_OWNER_FIELD as u32, 1, code);
                code.push(W::LocalSet(4));
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    cast(base),
                    W::Call(linker.import(Import::DomAdopt)),
                    W::LocalTee(2),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::LocalGet(2)], linker, code);
                code.push(W::End);
                level3::adopt_data(base, 3, 4, linker, code);
                level3::notify(1, None, 5, 3, linker, code)?;
                code.push(W::LocalGet(1));
            }
            Self::Owner => {
                // The arena document still owns the wrapper cache when Xerces
                // changes a shared child's owner during a clone callback.
                let document = instance(DocumentImpl, linker);
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                locals.push(ValType::I32);
                native(class, 0, code);
                code.extend([W::I32Const(doc::COPY_OWNER_SLOT),
                    W::Call(linker.import(Import::DocumentInt)), W::LocalTee(1),
                    W::If(BlockType::Result(PAYLOAD))]);
                field(class, doc::DOM_OWNER_FIELD as u32, 0, code);
                code.extend([cast(document), W::StructGet {
                    struct_type_index: document,
                    field_index: doc::DOM_COPY_OWNERS_FIELD as u32,
                }, cast(array), W::LocalGet(1), W::I32Const(1), W::I32Sub,
                    W::ArrayGet(array), W::Else]);
                field(class, doc::DOM_OWNER_FIELD as u32, 0, code);
                code.push(W::End);
            }
            Self::Same => code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            Self::Mutate(op) => {
                let reference = matches!(op, doc::DOM_INSERT | doc::DOM_REPLACE);
                let status = if reference { 3 } else { 2 };
                locals.push(ValType::I32);
                nonnull(1, linker, code);
                if op == doc::DOM_REPLACE {
                    nonnull(2, linker, code);
                }
                Mutation::new(status + 1).children(op, status, &mut locals, linker, code)?;
            }
            Self::Set(op) => {
                let aware = matches!(
                    op,
                    doc::DOM_SET_ATTRIBUTE_NS
                        | doc::DOM_HAS_ATTRIBUTE_NS
                        | doc::DOM_REMOVE_ATTRIBUTE_NS
                );
                let changing_attr =
                    matches!(op, doc::DOM_SET_ATTRIBUTE | doc::DOM_SET_ATTRIBUTE_NS);
                let contents = matches!(
                    op,
                    doc::DOM_SET_TEXT | doc::DOM_SET_NODE_VALUE | doc::DOM_REPLACE_WHOLE
                );
                let status = 2 + u32::from(aware) + u32::from(changing_attr);
                locals.push(ValType::I32);
                let attr = changing_attr || matches!(op, doc::DOM_REMOVE_ATTRIBUTE | doc::DOM_REMOVE_ATTRIBUTE_NS);
                let mutation = Mutation::new(status + if contents { 7 } else { 1 });
                if contents {
                    mutation.before_data(false, linker, code)?;
                    if op == doc::DOM_SET_TEXT {
                        mutation.replace_children(linker, code)?;
                    }
                } else if attr {
                    mutation.before_attribute(aware, changing_attr, linker, code)?;
                }
                native(class, 0, code);
                code.push(W::I32Const(op));
                if contents {
                    string_chars(1, true, linker, code)?;
                    extensions::range::mutate(Import::DomRangeBulk, status, &mut locals, linker, code);
                    mutation.finish(None, &mut locals, linker, code)?;
                    if op == doc::DOM_REPLACE_WHOLE {
                        code.extend([W::LocalGet(0), NULL, W::LocalGet(status), W::TypedSelect(PAYLOAD)]);
                    }
                    return Ok(locals);
                } else if aware {
                    string_chars(2, true, linker, code)?;
                    string_chars(1, true, linker, code)?;
                } else {
                    string_chars(1, true, linker, code)?;
                    code.push(NULL_CHARS.clone());
                }
                if changing_attr {
                    string_chars(status - 1, true, linker, code)?;
                } else {
                    code.push(NULL_CHARS.clone());
                }
                code.extend([
                    W::Call(linker.import(Import::DomSet)),
                    W::LocalTee(status),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                throw_dom(
                    [W::I32Const(0), W::LocalGet(status), W::I32Sub],
                    linker,
                    code,
                );
                code.push(W::End);
                if attr {
                    mutation.finish(Some((aware, changing_attr)), &mut locals, linker, code)?;
                }
                if matches!(
                    op,
                    doc::DOM_HAS_ATTRIBUTE
                        | doc::DOM_HAS_ATTRIBUTE_NS
                        | doc::DOM_IS_DEFAULT_NAMESPACE
                ) {
                    code.push(W::LocalGet(status));
                }
            }
            // This parser does not have a validating DTD grammar to mark ignorable whitespace.
            Self::SetStrict | Self::Normalize => {
                if matches!(self, Self::Normalize) {
                    Mutation::new(1).normalize(None, &mut locals, linker, code)?;
                }
                native(class, 0, code);
                if matches!(self, Self::SetStrict) {
                    code.extend([
                        W::I32Const(doc::DOM_STRICT_ON),
                        W::I32Const(doc::DOM_STRICT_OFF),
                        W::LocalGet(1),
                        W::Select,
                    ]);
                } else {
                    code.extend([W::I32Const(doc::DOM_NORMALIZE), NULL_CHARS]);
                    let status = 1 + locals.len() as u32;
                    locals.push(ValType::I32);
                    extensions::range::mutate(Import::DomRangeBulk, status, &mut locals, linker, code);
                    return Ok(locals);
                }
                code.extend([
                    NULL_CHARS.clone(),
                    NULL_CHARS.clone(),
                    NULL_CHARS.clone(),
                    W::Call(linker.import(Import::DomSet)),
                    W::Drop,
                ]);
            }
            Self::Characters(op) => {
                let (start, count, value, status) = match op {
                    doc::DOM_APPEND_DATA => (W::I32Const(0), W::I32Const(0), Some(1), 2),
                    doc::DOM_INSERT_DATA => (W::LocalGet(1), W::I32Const(0), Some(2), 3),
                    doc::DOM_REPLACE_DATA => (W::LocalGet(1), W::LocalGet(2), Some(3), 4),
                    doc::DOM_SPLIT_TEXT => (W::LocalGet(1), W::I32Const(0), None, 2),
                    _ => (W::LocalGet(1), W::LocalGet(2), None, 3),
                };
                locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
                let mutation = Mutation::new(status + 6);
                if op != doc::DOM_SUBSTRING {
                    mutation.before_data(op == doc::DOM_APPEND_DATA, linker, code)?;
                }
                native(class, 0, code);
                code.extend([W::I32Const(op), start, count]);
                if let Some(value) = value {
                    string_chars(value, true, linker, code)?;
                } else {
                    code.push(NULL_CHARS.clone());
                }
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::DomCharacters)),
                    W::LocalSet(status + 2),
                    W::LocalSet(status + 1),
                    W::LocalTee(status),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::LocalGet(status)], linker, code);
                code.push(W::End);
                if op != doc::DOM_SUBSTRING {
                    extensions::range::text_changed(op, status + 3, &mut locals, linker, code)?;
                    mutation.finish(None, &mut locals, linker, code)?;
                }
                match op {
                    doc::DOM_SUBSTRING => {
                        code.extend([
                            W::LocalGet(status + 2),
                            W::StructNew(linker.runtime_string()),
                        ]);
                    }
                    doc::DOM_SPLIT_TEXT => {
                        code.extend([W::I32Const(doc::XML_TEXT_NODE), W::LocalGet(status + 1)]);
                        field(class, 1, 0, code);
                        code.push(W::Call(linker.dom_node()));
                    }
                    _ => {}
                }
            }
            Self::Exception => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Extend16S,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: EXCEPTION_CODE,
                    },
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: exceptions::DETAIL_FIELD,
                    },
                ]);
            }
        }
        Ok(locals)
    }
}

impl Query {
    fn locals(self) -> u32 {
        match self {
            Self::NoName => 1,
            Self::Namespace => 3,
            _ => 2,
        }
    }

    fn arguments<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Name => {
                string_chars(1, true, linker, code)?;
                code.push(NULL_CHARS.clone());
            }
            Self::Namespace => {
                string_chars(2, true, linker, code)?;
                string_chars(1, true, linker, code)?;
            }
            _ => code.extend([NULL_CHARS.clone(), NULL_CHARS.clone()]),
        }
        Ok(())
    }
}

fn string_chars<R: Read + Seek>(
    local: u32,
    nullable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if nullable {
        code.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(RefType {
                nullable: true,
                heap_type: HeapType::Abstract {
                    shared: false,
                    ty: AbstractHeapType::Array,
                },
            }))),
            NULL_CHARS.clone(),
            W::Else,
        ]);
    }
    code.extend(standard::text(
        local,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    if nullable {
        code.push(W::End);
    }
    Ok(())
}

fn native(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, doc::DOM_HANDLE_FIELD as u32, local, code);
    code.push(W::RefAsNonNull);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn owner_document<R: Read + Seek>(
    class: u32,
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if owner == DocumentImpl {
        code.push(W::LocalGet(0));
        return;
    }
    let owner_field = doc::DOM_OWNER_FIELD as u32;
    let view = matches!(owner, NodeListImpl | AttributeMapImpl | EntityMapImpl | NotationMapImpl);
    let root_class = if view {
        linker.classes.load_builtin(Builtin::Document(NodeImpl))
    } else {
        class
    };
    let load_root = |code: &mut Vec<W<'static>>| {
        if view {
            field(class, owner_field, 0, code);
        } else {
            code.push(W::LocalGet(0));
        }
    };
    let load_owner = |code: &mut Vec<W<'static>>| {
        load_root(code);
        code.extend([
            cast(root_class),
            W::StructGet {
                struct_type_index: root_class,
                field_index: owner_field,
            },
        ]);
    };
    load_owner(code);
    if owner == NodeImpl || view {
        // A document's view is anchored to the document itself, whose owner is null.
        code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
        load_root(code);
        code.push(W::Else);
        load_owner(code);
        code.push(W::End);
    }
}

fn checked_node<R: Read + Seek>(
    local: u32,
    error: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let base = linker.classes.load_builtin(Builtin::Document(NodeImpl));
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(base)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw_dom([W::I32Const(error)], linker, code);
    code.push(W::End);
    native(base, local, code);
}

pub(super) fn throw_dom<R: Read + Seek>(
    error: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(Builtin::Document(DomException));
    code.extend([
        NULL.clone(),
        NULL.clone(),
        NULL.clone(),
        W::I32Const(0),
        NULL.clone(),
    ]);
    code.extend(error);
    code.extend([W::StructNew(exception), W::Throw(TAG)]);
}

pub(in crate::wasm::bytecode) fn new_document<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        NULL.clone(),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        NULL, NULL, NULL, NULL, W::I32Const(0), W::I32Const(0), NULL, NULL, NULL,
    ]);
    code.push(W::StructNew(instance(DocumentImpl, linker)));
    Ok(())
}

pub(in crate::wasm::bytecode) fn node_wrapper<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const KIND: u32 = 0;
    const ID: u32 = 1;
    const DOCUMENT: u32 = 2;
    const CACHE: u32 = 3;
    const CAPACITY: u32 = 4;
    const OLD: u32 = 5;
    const NODE: u32 = 6;
    const HANDLE: u32 = 7;

    let document = instance(DocumentImpl, linker);
    let base = linker.classes.load_builtin(Builtin::Document(NodeImpl));
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let signature = Signature {
        params: vec![Value::Int, Value::Int, Value::Ref(document)],
        result: Some(Value::Ref(base)),
    };
    let mut code = vec![
        W::LocalGet(KIND),
        W::I32Eqz,
        W::If(BlockType::Empty),
        NULL.clone(),
        W::Return,
        W::End,
        W::LocalGet(KIND),
        W::I32Const(doc::DOCUMENT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(DOCUMENT),
        W::Return,
        W::End,
    ];
    field(document, doc::DOM_CACHE_FIELD as u32, DOCUMENT, &mut code);
    code.extend([
        W::LocalTee(CACHE),
        cast(array),
        W::ArrayLen,
        W::LocalSet(CAPACITY),
        W::LocalGet(ID),
        W::LocalGet(CAPACITY),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(CACHE),
        W::LocalSet(OLD),
        W::LocalGet(CAPACITY),
        W::I32Const(2),
        W::I32Mul,
        W::LocalGet(ID),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(ID),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(CAPACITY),
        W::I32Const(2),
        W::I32Mul,
        W::I32LtU,
        W::Select,
        W::ArrayNewDefault(array),
        W::LocalTee(CACHE),
        cast(array),
        W::I32Const(0),
        W::LocalGet(OLD),
        cast(array),
        W::I32Const(0),
        W::LocalGet(CAPACITY),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(DOCUMENT),
        cast(document),
        W::LocalGet(CACHE),
        W::StructSet {
            struct_type_index: document,
            field_index: doc::DOM_CACHE_FIELD as u32,
        },
        W::End,
        W::LocalGet(CACHE),
        cast(array),
        W::LocalGet(ID),
        W::ArrayGet(array),
        W::LocalTee(NODE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NODE),
        W::Return,
        W::End,
    ]);
    native(document, DOCUMENT, &mut code);
    code.extend([
        W::LocalGet(ID),
        W::Call(linker.import(Import::DomHandle)),
        W::LocalSet(HANDLE),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (kind, class) in [
        (doc::ELEMENT, ElementImpl),
        (doc::XML_ATTRIBUTE, AttrImpl),
        (doc::XML_FRAGMENT, FragmentImpl),
        (doc::XML_DOCTYPE, DocumentTypeImpl),
        (doc::XML_ENTITY, EntityImpl),
        (doc::XML_ENTITY_REFERENCE, EntityReferenceImpl),
        (doc::XML_NOTATION, NotationImpl),
        (doc::XML_TEXT_NODE, TextImpl),
        (doc::XML_CDATA, CDataImpl),
        (doc::XML_COMMENT, CommentImpl),
        (doc::XML_INSTRUCTION, ProcessingInstructionImpl),
    ] {
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(HANDLE),
            W::LocalGet(DOCUMENT),
        ]);
        code.extend([NULL, NULL, NULL]);
        if class == DocumentTypeImpl {
            code.extend([NULL, NULL]);
        }
        code.extend([W::StructNew(instance(class, linker)), W::Br(1), W::End]);
    }
    code.extend([
        W::Unreachable,
        W::End,
        W::LocalSet(NODE),
        W::LocalGet(CACHE),
        cast(array),
        W::LocalGet(ID),
        W::LocalGet(NODE),
        W::ArraySet(array),
        W::LocalGet(NODE),
        W::End,
    ]);
    Ok((
        signature,
        Body::new([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, EXTERN], code),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm::bytecode::{declarations, reflection::Kind};

    #[test]
    fn dom_exception_constructors_include_the_short_code() {
        for class in [DomException, EventException, LSException, RangeException] {
            for release in [8, 11, 17, 21, 25] {
                let constructors =
                    declarations::members(Builtin::Document(class), Kind::Constructor, release);
                assert_eq!(constructors.len(), 1, "{}", class.name());
                assert_eq!(constructors[0].1.descriptor, "(SLjava/lang/String;)V");
            }
        }
    }
}

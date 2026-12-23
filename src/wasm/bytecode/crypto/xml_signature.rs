//! JSR 105 DOM signature bindings for binary archives.

mod applied;
mod context;
mod results;
mod keyinfo;
mod service;
use context::*;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, INTERFACE, PROTECTED, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, document as doc, xml_signature as ds},
};

use super::{
    Builtin, Class, Class::*, EXTERN, Linker, PAYLOAD, cast, fail_if, field, instance, literal,
    native, nonnull, set_field, virtual_call,
};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    documents, exceptions, standard,
};

const NONE: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const NO_HANDLE: W<'static> = W::RefNull(RefType::EXTERNREF.heap_type);
const ARGUMENT: Builtin = Builtin::IllegalArgumentException;
const UNSUPPORTED: Builtin = Builtin::UnsupportedOperationException;
const MARSHAL: Builtin = Builtin::Crypto(XmlMarshalError);
const SIGNATURE: Builtin = Builtin::Crypto(XmlSignatureError);
const KEY: u32 = 0;
const PREFIX: u32 = 1;
const IDS: u32 = 2;
const NODE: u32 = 9;
const NEXT: u32 = 10;
const NODE_RESULT: &str = "()Lorg/w3c/dom/Node;";
const NODE_SET: &str = "(Lorg/w3c/dom/Node;)V";
const GET_LIST: &str = "()Ljava/util/List;";
const GET_PARAM: &str = "()Ljava/security/spec/AlgorithmParameterSpec;";
const GET_STRING: &str = "()Ljava/lang/String;";
const SELECT: &str = "(Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;Ljavax/xml/crypto/KeySelector$Purpose;Ljavax/xml/crypto/AlgorithmMethod;Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/KeySelectorResult;";
const GET_KEY: &str = "()Ljava/security/Key;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Cause,
    Trace(&'static str),
    Stream(i32),
    Algorithm(i32),
    AlgorithmName,
    FactoryProvider(u8),
    Dereferenced,
    Reference(u8),
    Info(bool),
    New(bool),
    Read(bool),
    ReadKeyInfo,
    DomStructure,
    GetNode,
    Run(i32),
    ContextInit(bool),
    ContextGet(u32),
    ContextSet(u32),
    RegisterId,
    Octets(bool),
    UriError,
    Lookup(u32, bool),
    IdIterator,
    Structure(Class, bool),
    Abstract,
    Text(i32),
    Value(i32),
    Part(i32, Class),
    Method(i32, Class),
    List(i32),
    Empty,
    Feature,
    OpenKeyFactory(u8),
    ExtraKey(keyinfo::Method),
    DomMechanism,
    KeyInfo(bool),
    Name,
    X509Data,
    IssuerSerial,
    SerialNumber,
    KeyValue,
    PublicKey,
    KeyInfoPart,
    TransformFactory(u8),
    SelectorInit,
    MakeSelector,
    Select,
    SelectorKey,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (XmlUriError | XmlKeySelectorError | XmlMarshalError | NoMechanism | XmlSignatureError | XmlTransformError, "getCause", "()Ljava/lang/Throwable;") => Self::Cause,
        (XmlUriError | XmlKeySelectorError | XmlMarshalError | NoMechanism | XmlSignatureError | XmlTransformError, "printStackTrace", "()V") => Self::Trace("()V"),
        (XmlUriError | XmlKeySelectorError | XmlMarshalError | NoMechanism | XmlSignatureError | XmlTransformError, "printStackTrace", "(Ljava/io/PrintStream;)V") => Self::Trace("(Ljava/io/PrintStream;)V"),
        (XmlUriError | XmlKeySelectorError | XmlMarshalError | NoMechanism | XmlSignatureError | XmlTransformError, "printStackTrace", "(Ljava/io/PrintWriter;)V") => Self::Trace("(Ljava/io/PrintWriter;)V"),
        (XmlCanonical | DigestMethod | XmlMethod, "getParameterSpec", GET_PARAM) => Self::Abstract,
        (XmlSignature | XmlSignatureImpl, "getKeySelectorResult", "()Ljavax/xml/crypto/KeySelectorResult;") => Self::ContextGet(1),
        (XmlInfo | XmlInfoImpl, "getCanonicalizedData", "()Ljava/io/InputStream;") => Self::Stream(ds::CANONICAL_BYTES),
        (XmlReference | XmlReferenceImpl, "getDigestInputStream", "()Ljava/io/InputStream;") => Self::Stream(ds::DIGEST_BYTES),
        (XmlTransformService, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/TransformService;") => Self::TransformFactory(0),
        (XmlTransformService, "getInstance", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/TransformService;") => Self::TransformFactory(1),
        (XmlTransformService, "getInstance", "(Ljava/lang/String;Ljava/lang/String;Ljava/security/Provider;)Ljavax/xml/crypto/dsig/TransformService;") => Self::TransformFactory(2),
        (XmlTransformService, "getAlgorithm", GET_STRING) => Self::ContextGet(0),
        (XmlTransformService, "getMechanismType", GET_STRING) => Self::ContextGet(1),
        (XmlTransformService, "getProvider", "()Ljava/security/Provider;") => Self::ContextGet(2),
        (XmlTransformService, "init", "(Ljavax/xml/crypto/dsig/spec/TransformParameterSpec;)V") => Self::Abstract,
        (XmlTransformService, "init" | "marshalParams", "(Ljavax/xml/crypto/XMLStructure;Ljavax/xml/crypto/XMLCryptoContext;)V") => Self::Abstract,
        (XmlTransform, "getParameterSpec", GET_PARAM) => Self::Abstract,
        (XmlTransform, "transform", "(Ljavax/xml/crypto/Data;Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/Data;" | "(Ljavax/xml/crypto/Data;Ljavax/xml/crypto/XMLCryptoContext;Ljava/io/OutputStream;)Ljavax/xml/crypto/Data;") => Self::Abstract,
        (XmlNodeSet, "iterator", "()Ljava/util/Iterator;") => Self::Abstract,
        (XmlDereferencer, "dereference", "(Ljavax/xml/crypto/URIReference;Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/Data;") => Self::Abstract,
        (XmlDomUri, "getHere", NODE_RESULT) => Self::Abstract,
        (XmlUriError, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;Ljavax/xml/crypto/URIReference;)V") => Self::UriError,
        (XmlUriError, "getURIReference", "()Ljavax/xml/crypto/URIReference;") => Self::ContextGet(exceptions::THROWABLE_FIELDS.len() as u32),
        (XmlOctets, "<init>", "(Ljava/io/InputStream;)V") => Self::Octets(false),
        (XmlOctets, "<init>", "(Ljava/io/InputStream;Ljava/lang/String;Ljava/lang/String;)V") => Self::Octets(true),
        (XmlOctets, "getOctetStream", "()Ljava/io/InputStream;") => Self::ContextGet(0),
        (XmlOctets, "getURI", GET_STRING) => Self::ContextGet(1),
        (XmlOctets, "getMimeType", GET_STRING) => Self::ContextGet(2),
        (XmlDomContext | XmlFactory | XmlTransformService, "<init>", "()V") => Self::SelectorInit,
        (XmlContext | XmlDomContext, "getBaseURI", GET_STRING) => Self::ContextGet(BASE_URI),
        (XmlContext | XmlDomContext, "setBaseURI", "(Ljava/lang/String;)V") => Self::ContextSet(BASE_URI),
        (XmlContext | XmlDomContext, "getURIDereferencer", "()Ljavax/xml/crypto/URIDereferencer;") => Self::ContextGet(DEREF),
        (XmlContext | XmlDomContext, "setURIDereferencer", "(Ljavax/xml/crypto/URIDereferencer;)V") => Self::ContextSet(DEREF),
        (XmlContext | XmlDomContext, "getNamespacePrefix", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Self::Lookup(NAMESPACES, false),
        (XmlContext | XmlDomContext, "putNamespacePrefix", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Self::Lookup(NAMESPACES, true),
        (XmlContext | XmlDomContext, "getProperty", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::Lookup(PROPERTIES, false),
        (XmlContext | XmlDomContext, "setProperty", "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Lookup(PROPERTIES, true),
        (XmlContext | XmlDomContext, "get", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Lookup(OBJECTS, false),
        (XmlContext | XmlDomContext, "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Lookup(OBJECTS, true),
        (XmlDomContext, "getElementById", "(Ljava/lang/String;)Lorg/w3c/dom/Element;") => Self::Lookup(ELEMENTS, false),
        (XmlDomContext, "iterator", "()Ljava/util/Iterator;") => Self::IdIterator,
        (XmlFactory, "newManifest", "(Ljava/util/List;)Ljavax/xml/crypto/dsig/Manifest;") => Self::Structure(XmlManifestImpl, false),
        (XmlFactory, "newManifest", "(Ljava/util/List;Ljava/lang/String;)Ljavax/xml/crypto/dsig/Manifest;") => Self::Structure(XmlManifestImpl, true),
        (XmlFactory, "newSignatureProperty", "(Ljava/util/List;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/SignatureProperty;") => Self::Structure(XmlPropertyImpl, true),
        (XmlFactory, "newSignatureProperties", "(Ljava/util/List;Ljava/lang/String;)Ljavax/xml/crypto/dsig/SignatureProperties;") => Self::Structure(XmlPropertiesImpl, true),
        (XmlFactory, "newXMLObject", "(Ljava/util/List;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/XMLObject;") => Self::Structure(XmlObjectImpl, true),
        (XmlProperties | XmlPropertiesImpl, "getProperties", GET_LIST) => Self::ContextGet(0),
        (XmlManifest | XmlManifestImpl, "getReferences", GET_LIST) => Self::ContextGet(0),
        (XmlObject | XmlObjectImpl | XmlProperty | XmlPropertyImpl, "getContent", GET_LIST) => Self::ContextGet(0),
        (XmlProperty | XmlPropertyImpl, "getTarget", GET_STRING) => Self::ContextGet(2),
        (XmlProperties | XmlPropertiesImpl | XmlProperty | XmlPropertyImpl | XmlObject | XmlObjectImpl | XmlManifest | XmlManifestImpl, "getId", GET_STRING) => Self::ContextGet(1),
        (XmlObject | XmlObjectImpl, "getMimeType", GET_STRING) => Self::ContextGet(2),
        (XmlObject | XmlObjectImpl, "getEncoding", GET_STRING) => Self::ContextGet(3),
        (XmlFactory, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/XMLSignatureFactory;") => Self::FactoryProvider(1),
        (XmlFactory, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/xml/crypto/dsig/XMLSignatureFactory;") => Self::FactoryProvider(2),
        (XmlFactory, "getProvider", "()Ljava/security/Provider;") => Self::FactoryProvider(0),
        (XmlFactory, "getURIDereferencer", "()Ljavax/xml/crypto/URIDereferencer;") => Self::ExtraKey(keyinfo::Method::Resolver),
        (XmlReference | XmlReferenceImpl, "getDereferencedData", "()Ljavax/xml/crypto/Data;") => Self::Dereferenced,
        (XmlFactory, "newReference", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/DigestMethod;Ljava/util/List;Ljavax/xml/crypto/Data;Ljava/util/List;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/Reference;") => Self::Reference(3),
        (XmlFactory, "getKeyInfoFactory", "()Ljavax/xml/crypto/dsig/keyinfo/KeyInfoFactory;") => Self::OpenKeyFactory(2),
        (XmlKeyFactory, "getInstance", "()Ljavax/xml/crypto/dsig/keyinfo/KeyInfoFactory;") => Self::OpenKeyFactory(0),
        (XmlKeyFactory, "getInstance", "(Ljava/lang/String;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfoFactory;") => Self::OpenKeyFactory(1),
        (XmlKeyFactory, "<init>", "()V") => Self::SelectorInit,
        (XmlKeyFactory, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfoFactory;") => Self::ExtraKey(keyinfo::Method::Provider(1)),
        (XmlKeyFactory, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfoFactory;") => Self::ExtraKey(keyinfo::Method::Provider(2)),
        (XmlKeyFactory, "getProvider", "()Ljava/security/Provider;") => Self::ExtraKey(keyinfo::Method::Provider(0)),
        (XmlKeyFactory, "getURIDereferencer", "()Ljavax/xml/crypto/URIDereferencer;") => Self::ExtraKey(keyinfo::Method::Resolver),
        (XmlKeyFactory, "newPGPData", "([B)Ljavax/xml/crypto/dsig/keyinfo/PGPData;") => Self::ExtraKey(keyinfo::Method::Pgp(1)),
        (XmlKeyFactory, "newPGPData", "([BLjava/util/List;)Ljavax/xml/crypto/dsig/keyinfo/PGPData;") => Self::ExtraKey(keyinfo::Method::Pgp(2)),
        (XmlKeyFactory, "newPGPData", "([B[BLjava/util/List;)Ljavax/xml/crypto/dsig/keyinfo/PGPData;") => Self::ExtraKey(keyinfo::Method::Pgp(3)),
        (XmlKeyFactory, "newRetrievalMethod", "(Ljava/lang/String;)Ljavax/xml/crypto/dsig/keyinfo/RetrievalMethod;") => Self::ExtraKey(keyinfo::Method::Retrieval(false)),
        (XmlKeyFactory, "newRetrievalMethod", "(Ljava/lang/String;Ljava/lang/String;Ljava/util/List;)Ljavax/xml/crypto/dsig/keyinfo/RetrievalMethod;") => Self::ExtraKey(keyinfo::Method::Retrieval(true)),
        (XmlPgpData | XmlPgpImpl,"getKeyId","()[B") => Self::Value(ds::PGP_ID),
        (XmlPgpData | XmlPgpImpl,"getKeyPacket","()[B") => Self::Value(ds::PGP_PACKET),
        (XmlPgpData | XmlPgpImpl,"getExternalElements",GET_LIST) => Self::ExtraKey(keyinfo::Method::External),
        (XmlRetrieval | XmlRetrievalImpl,"getURI",GET_STRING) => Self::Text(ds::URI),
        (XmlRetrievalImpl,"getType",GET_STRING) => Self::Text(ds::TYPE),
        (XmlRetrievalImpl,"getHere",NODE_RESULT) => Self::ExtraKey(keyinfo::Method::Here),
        (XmlRetrieval | XmlRetrievalImpl,"getTransforms",GET_LIST) => Self::List(ds::TRANSFORMS),
        (XmlRetrieval | XmlRetrievalImpl,"dereference","(Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/Data;") => Self::ExtraKey(keyinfo::Method::Dereference),
        (XmlDereferencerImpl,"dereference","(Ljavax/xml/crypto/URIReference;Ljavax/xml/crypto/XMLCryptoContext;)Ljavax/xml/crypto/Data;") => Self::ExtraKey(keyinfo::Method::Resolve),
        (XmlNodeSetImpl,"iterator","()Ljava/util/Iterator;") => Self::ExtraKey(keyinfo::Method::Iterator),
        (XmlKeyInfo | XmlKeyInfoImpl,"marshal","(Ljavax/xml/crypto/XMLStructure;Ljavax/xml/crypto/XMLCryptoContext;)V") => Self::ExtraKey(keyinfo::Method::Marshal),
        (XmlKeyFactory, "getMechanismType", GET_STRING) => Self::DomMechanism,
        (XmlKeyFactory, "newKeyInfo", "(Ljava/util/List;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;") => Self::KeyInfo(false),
        (XmlKeyFactory, "newKeyInfo", "(Ljava/util/List;Ljava/lang/String;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;") => Self::KeyInfo(true),
        (XmlKeyFactory, "newKeyName", "(Ljava/lang/String;)Ljavax/xml/crypto/dsig/keyinfo/KeyName;") => Self::Name,
        (XmlKeyFactory, "newX509Data", "(Ljava/util/List;)Ljavax/xml/crypto/dsig/keyinfo/X509Data;") => Self::X509Data,
        (XmlKeyFactory, "newX509IssuerSerial", "(Ljava/lang/String;Ljava/math/BigInteger;)Ljavax/xml/crypto/dsig/keyinfo/X509IssuerSerial;") => Self::IssuerSerial,
        (XmlKeyFactory, "unmarshalKeyInfo", "(Ljavax/xml/crypto/XMLStructure;)Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;") => Self::ReadKeyInfo,
        (XmlKeyName | XmlKeyNameImpl, "getName", GET_STRING) => Self::Text(ds::ID),
        (XmlX509Data | XmlX509DataImpl, "getContent", GET_LIST) => Self::List(ds::X509_ENTRIES),
        (XmlIssuerSerial | XmlIssuerSerialImpl, "getIssuerName", GET_STRING) => Self::Text(ds::ID),
        (XmlIssuerSerial | XmlIssuerSerialImpl, "getSerialNumber", "()Ljava/math/BigInteger;") => Self::SerialNumber,
        (XmlDomStructure, "<init>", NODE_SET) => Self::DomStructure,
        (XmlDomStructure, "getNode", NODE_RESULT) => Self::GetNode,
        (XmlKeyFactory, "newKeyValue", "(Ljava/security/PublicKey;)Ljavax/xml/crypto/dsig/keyinfo/KeyValue;") => Self::KeyValue,
        (XmlKeyValue | XmlKeyValueImpl, "getPublicKey", "()Ljava/security/PublicKey;") => Self::PublicKey,
        (XmlKeyInfo | XmlKeyInfoImpl, "getId", GET_STRING) => Self::Text(ds::ID),
        (XmlKeyInfo | XmlKeyInfoImpl, "getContent", GET_LIST) => Self::List(ds::KEY_VALUES),
        (XmlKeySelector, "<init>", "()V") => Self::SelectorInit,
        (XmlKeySelector, "singletonKeySelector", "(Ljava/security/Key;)Ljavax/xml/crypto/KeySelector;") => Self::MakeSelector,
        (XmlKeySelector | XmlSingletonSelector, "select", SELECT) => Self::Select,
        (XmlKeySelectorResult | XmlSingletonSelector, "getKey", GET_KEY) => Self::SelectorKey,
        (XmlSelectorPurpose, "toString", GET_STRING) => Self::AlgorithmName,
        (XmlFactory, "newSignatureMethod", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/spec/SignatureMethodParameterSpec;)Ljavax/xml/crypto/dsig/SignatureMethod;") => Self::Algorithm(ds::SIGNATURE_ALGORITHM),
        (XmlFactory, "newCanonicalizationMethod", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/spec/C14NMethodParameterSpec;)Ljavax/xml/crypto/dsig/CanonicalizationMethod;") => Self::Algorithm(ds::CANONICAL_ALGORITHM),
        (XmlFactory, "newCanonicalizationMethod", "(Ljava/lang/String;Ljavax/xml/crypto/XMLStructure;)Ljavax/xml/crypto/dsig/CanonicalizationMethod;") => Self::Algorithm(ds::CANONICAL_ALGORITHM),
        (XmlFactory, "newTransform", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/spec/TransformParameterSpec;)Ljavax/xml/crypto/dsig/Transform;") => Self::Algorithm(ds::TRANSFORM_ALGORITHM),
        (XmlFactory, "newTransform", "(Ljava/lang/String;Ljavax/xml/crypto/XMLStructure;)Ljavax/xml/crypto/dsig/Transform;") => Self::Algorithm(ds::TRANSFORM_ALGORITHM),
        (XmlFactory, "newReference", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/DigestMethod;)Ljavax/xml/crypto/dsig/Reference;") => Self::Reference(0),
        (XmlFactory, "newReference", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/DigestMethod;Ljava/util/List;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/Reference;") => Self::Reference(1),
        (XmlFactory, "newReference", "(Ljava/lang/String;Ljavax/xml/crypto/dsig/DigestMethod;Ljava/util/List;Ljava/lang/String;Ljava/lang/String;[B)Ljavax/xml/crypto/dsig/Reference;") => Self::Reference(2),
        (XmlFactory, "newSignedInfo", "(Ljavax/xml/crypto/dsig/CanonicalizationMethod;Ljavax/xml/crypto/dsig/SignatureMethod;Ljava/util/List;)Ljavax/xml/crypto/dsig/SignedInfo;") => Self::Info(false),
        (XmlFactory, "newSignedInfo", "(Ljavax/xml/crypto/dsig/CanonicalizationMethod;Ljavax/xml/crypto/dsig/SignatureMethod;Ljava/util/List;Ljava/lang/String;)Ljavax/xml/crypto/dsig/SignedInfo;") => Self::Info(true),
        (XmlFactory, "newXMLSignature", "(Ljavax/xml/crypto/dsig/SignedInfo;Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;)Ljavax/xml/crypto/dsig/XMLSignature;") => Self::New(false),
        (XmlFactory, "newXMLSignature", "(Ljavax/xml/crypto/dsig/SignedInfo;Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;Ljava/util/List;Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/crypto/dsig/XMLSignature;") => Self::New(true),
        (XmlFactory, "unmarshalXMLSignature", "(Ljavax/xml/crypto/XMLStructure;)Ljavax/xml/crypto/dsig/XMLSignature;") => Self::Read(true),
        (XmlFactory, "unmarshalXMLSignature", "(Ljavax/xml/crypto/dsig/XMLValidateContext;)Ljavax/xml/crypto/dsig/XMLSignature;") => Self::Read(false),
        (XmlMethodImpl | XmlCanonicalImpl | XmlTransformImpl, "getAlgorithm", GET_STRING) => Self::AlgorithmName,
        (XmlMethodImpl | XmlCanonicalImpl | XmlTransformImpl, "getParameterSpec", GET_PARAM) => Self::ContextGet(1),
        (XmlDomSign | XmlDomVerify, "<init>", "(Ljava/security/Key;Lorg/w3c/dom/Node;)V") => Self::ContextInit(false),
        (XmlDomSign | XmlDomVerify, "<init>", "(Ljavax/xml/crypto/KeySelector;Lorg/w3c/dom/Node;)V") => Self::ContextInit(false),
        (XmlDomSign, "<init>", "(Ljavax/xml/crypto/KeySelector;Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)V") => Self::ContextInit(true),
        (XmlContext | XmlDomContext, "getKeySelector", "()Ljavax/xml/crypto/KeySelector;") => Self::ContextGet(KEY),
        (XmlContext | XmlDomContext, "setKeySelector", "(Ljavax/xml/crypto/KeySelector;)V") => Self::ContextSet(KEY),
        (XmlDomSign, "<init>", "(Ljava/security/Key;Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)V") => Self::ContextInit(true),
        (XmlDomSign, "setParent", NODE_SET) => Self::ContextSet(NODE),
        (XmlDomVerify, "setNode", NODE_SET) => Self::ContextSet(NODE),
        (XmlDomSign, "getParent", NODE_RESULT) => Self::ContextGet(NODE),
        (XmlDomVerify, "getNode", NODE_RESULT) => Self::ContextGet(NODE),
        (XmlDomSign, "setNextSibling", NODE_SET) => Self::ContextSet(NEXT),
        (XmlDomSign, "getNextSibling", NODE_RESULT) => Self::ContextGet(NEXT),
        (XmlContext | XmlDomContext, "setDefaultNamespacePrefix", "(Ljava/lang/String;)V") => Self::ContextSet(PREFIX),
        (XmlContext | XmlDomContext, "getDefaultNamespacePrefix", GET_STRING) => Self::ContextGet(PREFIX),
        (XmlDomContext, "setIdAttributeNS", "(Lorg/w3c/dom/Element;Ljava/lang/String;Ljava/lang/String;)V") => Self::RegisterId,
        (XmlSignature | XmlSignatureImpl, "sign", "(Ljavax/xml/crypto/dsig/XMLSignContext;)V") => Self::Run(ds::SIGN),
        (XmlSignature | XmlSignatureImpl, "validate", "(Ljavax/xml/crypto/dsig/XMLValidateContext;)Z") => Self::Run(ds::VERIFY),
        (XmlSigValue | XmlSigValueImpl, "validate", "(Ljavax/xml/crypto/dsig/XMLValidateContext;)Z") => Self::Run(ds::VERIFY_VALUE),
        (XmlReference | XmlReferenceImpl, "validate", "(Ljavax/xml/crypto/dsig/XMLValidateContext;)Z") => Self::Run(ds::VERIFY_REFERENCE),
        (XmlSignature | XmlSignatureImpl | XmlInfo | XmlInfoImpl | XmlReference | XmlReferenceImpl, "getId", GET_STRING) => Self::Text(ds::ID),
        (XmlSigValue | XmlSigValueImpl, "getId", GET_STRING) => Self::Text(ds::SIGNATURE_VALUE_ID),
        (XmlUriReference | XmlReferenceImpl, "getURI", GET_STRING) => Self::Text(ds::URI),
        (XmlUriReference | XmlReferenceImpl, "getType", GET_STRING) => Self::Text(ds::TYPE),
        (XmlSignature | XmlSignatureImpl, "getSignedInfo", "()Ljavax/xml/crypto/dsig/SignedInfo;") => Self::Part(ds::SIGNED_INFO, XmlInfoImpl),
        (XmlSignature | XmlSignatureImpl, "getSignatureValue", "()Ljavax/xml/crypto/dsig/XMLSignature$SignatureValue;") => Self::Part(ds::SIGNATURE_VALUE, XmlSigValueImpl),
        (XmlSignature | XmlSignatureImpl, "getKeyInfo", "()Ljavax/xml/crypto/dsig/keyinfo/KeyInfo;") => Self::KeyInfoPart,
        (XmlSignature | XmlSignatureImpl, "getObjects", GET_LIST) => Self::Empty,
        (XmlInfo | XmlInfoImpl, "getCanonicalizationMethod", "()Ljavax/xml/crypto/dsig/CanonicalizationMethod;") => Self::Method(ds::CANONICAL_URI, XmlCanonicalImpl),
        (XmlInfo | XmlInfoImpl, "getSignatureMethod", "()Ljavax/xml/crypto/dsig/SignatureMethod;") => Self::Method(ds::SIGNATURE_URI, XmlMethodImpl),
        (XmlInfo | XmlInfoImpl, "getReferences", GET_LIST) => Self::List(ds::REFERENCES),
        (XmlReference | XmlReferenceImpl, "getDigestMethod", "()Ljavax/xml/crypto/dsig/DigestMethod;") => Self::Method(ds::DIGEST_URI, XmlDigest),
        (XmlReference | XmlReferenceImpl, "getTransforms", GET_LIST) => Self::List(ds::TRANSFORMS),
        (XmlReference | XmlReferenceImpl, "getDigestValue", "()[B") => Self::Value(ds::EXPECTED_DIGEST),
        (XmlReference | XmlReferenceImpl, "getCalculatedDigestValue", "()[B") => Self::Value(ds::CALCULATED_DIGEST),
        (XmlSigValue | XmlSigValueImpl, "getValue", "()[B") => Self::Value(ds::SIGNATURE_VALUE),
        (XmlFactory | XmlMethodImpl | XmlCanonicalImpl | XmlTransformImpl | XmlSignatureImpl | XmlInfoImpl | XmlReferenceImpl | XmlSigValueImpl | XmlKeyInfoImpl | XmlKeyValueImpl | XmlKeyFactory | XmlPgpImpl | XmlRetrievalImpl | XmlKeyNameImpl | XmlX509DataImpl | XmlIssuerSerialImpl | XmlDomStructure | XmlManifestImpl | XmlPropertyImpl | XmlPropertiesImpl | XmlObjectImpl, "isFeatureSupported", "(Ljava/lang/String;)Z") => Self::Feature,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self, class: Class) -> u16 {
        match self {
            Self::FactoryProvider(0) => PUBLIC | crate::java::classfile::FINAL,
            Self::ContextGet(_) if class == XmlTransformService => PUBLIC | crate::java::classfile::FINAL,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::FactoryProvider(1 | 2) | Self::ExtraKey(keyinfo::Method::Provider(1 | 2)) | Self::TransformFactory(_) | Self::OpenKeyFactory(0 | 1) | Self::MakeSelector => PUBLIC | STATIC,
            Self::SelectorInit => PROTECTED,
            Self::Select if class == XmlKeySelector => PUBLIC | ABSTRACT,
            _ if class.access() & INTERFACE != 0 => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if owner.access() & INTERFACE != 0 || matches!(self, Self::Abstract) {
            code.push(W::Unreachable);
            return Ok(Vec::new());
        }
        match self {
            Self::Cause => {
                code.push(W::LocalGet(0));
                code.extend(exceptions::get_cause(class));
                Ok(vec![])
            }
            Self::Trace(descriptor) => results::trace(class, descriptor, linker, code),
            Self::Stream(which) => results::stream(class, which, linker, code),
            Self::TransformFactory(mode) => service::resolve(mode, class, linker, code),
            Self::Algorithm(kind) => algorithm(kind, linker, code),
            Self::ExtraKey(method) => method.emit(class, linker, code),
            Self::OpenKeyFactory(arity) => {
                if arity == 1 {
                    nonnull(0, linker, code);
                    code.extend([
                        W::LocalGet(0),
                        literal("DOM", linker),
                        W::Call(linker.string_equals()),
                        W::I32Eqz,
                    ]);
                    fail_if(Builtin::Crypto(NoMechanism), linker, code);
                }
                code.push(W::StructNew(instance(XmlKeyFactoryImpl, linker)));
                Ok(vec![])
            }
            Self::DomMechanism => {
                code.push(literal("DOM", linker));
                Ok(vec![])
            }
            Self::KeyInfo(named) => key_info(named, linker, code),
            Self::KeyValue => key_value(linker, code),
            Self::KeyInfoPart => {
                read_key_info(class, 1, linker, code);
                Ok(vec![EXTERN])
            }
            Self::PublicKey => {
                native(class, code);
                code.extend([
                    W::Call(linker.import(Import::XmlDsigPublicKey)),
                    W::LocalSet(1),
                ]);
                super::signature::wrap_key(1,false,linker,code);
                Ok(vec![EXTERN])
            }
            Self::SelectorInit => Ok(vec![]),
            Self::MakeSelector => {
                nonnull(0, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(instance(XmlSingletonSelector, linker)),
                ]);
                Ok(vec![])
            }
            Self::Select => {
                code.push(if owner == XmlKeySelector {
                    W::Unreachable
                } else {
                    W::LocalGet(0)
                });
                Ok(vec![])
            }
            Self::SelectorKey => {
                field(class, KEY, 0, code);
                Ok(vec![])
            }

            Self::AlgorithmName => {
                field(class, 0, 0, code);
                Ok(vec![])
            }
            Self::FactoryProvider(mode) => keyinfo::provider(mode, XmlFactoryImpl, linker, code),
            Self::Dereferenced => applied::cached(class, linker, code),
            Self::Reference(3) => applied::reference(class, linker, code),
            Self::Reference(arity) => reference(arity, linker, code),
            Self::Info(named) => signed_info(named, linker, code),
            Self::New(named) => new_signature(named, linker, code),
            Self::Read(structure) => read_signature(structure, false, linker, code),
            Self::ReadKeyInfo => read_signature(true, true, linker, code),
            Self::DomStructure => {
                nonnull(1, linker, code);
                set_field(class, 0, [W::LocalGet(1)], code);
                Ok(vec![])
            }
            Self::GetNode => {
                field(class, 0, 0, code);
                Ok(vec![])
            }
            Self::Name => {
                nonnull(1, linker, code);
                text(1, false, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::XmlDsigKeyName)),
                    W::StructNew(instance(XmlKeyNameImpl, linker)),
                ]);
                Ok(vec![])
            }
            Self::X509Data => {
                list_array(1, false, linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::XmlDsigX509Data)),
                    W::LocalSet(2),
                    W::LocalTee(3),
                    W::I32Const(ds::UNSUPPORTED),
                    W::I32Eq,
                ]);
                fail_if(Builtin::ClassCastException, linker, code);
                code.push(W::LocalGet(3));
                fail_if(ARGUMENT, linker, code);
                code.extend([
                    W::LocalGet(2),
                    W::StructNew(instance(XmlX509DataImpl, linker)),
                ]);
                Ok(vec![EXTERN, ValType::I32])
            }
            Self::IssuerSerial => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                text(1, false, linker, code)?;
                super::big_integer::local_value(2, linker, code);
                code.extend([
                    W::Call(linker.import(Import::XmlDsigIssuerSerial)),
                    W::LocalTee(3),
                    W::RefIsNull,
                ]);
                fail_if(ARGUMENT, linker, code);
                code.extend([
                    W::LocalGet(3),
                    W::StructNew(instance(XmlIssuerSerialImpl, linker)),
                ]);
                Ok(vec![EXTERN])
            }
            Self::SerialNumber => {
                native(class, code);
                code.extend([
                    W::I32Const(ds::ISSUER_SERIAL_NUMBER),
                    W::I32Const(0),
                    W::Call(linker.import(Import::XmlDsigPart)),
                    W::StructNew(instance(BigInteger, linker)),
                ]);
                Ok(vec![])
            }

            Self::Run(operation) => run(class, operation, linker, code),
            Self::ContextInit(next) => context_init(class, owner, next, linker, code),
            Self::ContextGet(index) => {
                field(class, index, 0, code);
                Ok(vec![])
            }
            Self::ContextSet(index) => {
                if index == BASE_URI {
                    check_uri(class, linker, code)?;
                }
                if index == NODE {
                    nonnull(1, linker, code);
                }
                set_field(class, index, [W::LocalGet(1)], code);
                Ok(vec![])
            }
            Self::Abstract => unreachable!(),
            Self::Octets(named) => {
                nonnull(1, linker, code);
                for i in 0..if named { 3 } else { 1 } {
                    set_field(class, i, [W::LocalGet(i + 1)], code);
                }
                Ok(vec![])
            }
            Self::UriError => uri_error(class, linker, code),
            Self::Lookup(slot, put) => lookup(class, slot, put, linker, code),
            Self::IdIterator => id_iterator(class, linker, code),
            Self::Structure(kind, named) => structure(class, kind, named, linker, code),
            Self::RegisterId => register_id(class, linker, code),
            Self::Text(index) => {
                read_text(class, index, W::I32Const(0), 1, linker, code)?;
                Ok(vec![PAYLOAD])
            }
            Self::Value(index) => {
                native(class, code);
                code.push(W::I32Const(index));
                array_template("[B", linker, code)?;
                code.push(W::Call(linker.import(Import::XmlDsigValue)));
                Ok(vec![])
            }
            Self::Part(part, result) => {
                native(class, code);
                if part != ds::SIGNATURE_VALUE {
                    code.extend([
                        W::I32Const(part),
                        W::I32Const(0),
                        W::Call(linker.import(Import::XmlDsigPart)),
                    ]);
                }
                if result == XmlInfoImpl {
                    code.push(NONE);
                }
                code.push(W::StructNew(instance(result, linker)));
                Ok(vec![])
            }
            Self::Method(index, result) => {
                if result == XmlDigest {
                    code.push(NO_HANDLE);
                }
                read_text(class, index, W::I32Const(0), 1, linker, code)?;
                if result != XmlDigest {
                    code.push(NONE);
                }
                code.push(W::StructNew(instance(result, linker)));
                Ok(vec![PAYLOAD])
            }
            Self::List(index) => read_list(class, index, linker, code),
            Self::Empty => {
                collections::snapshot_list(linker, code, |linker, code| {
                    array_template("[Ljava/lang/Object;", linker, code)
                })?;
                Ok(vec![])
            }
            Self::Feature => {
                nonnull(1, linker, code);
                code.push(W::I32Const(0));
                Ok(vec![])
            }
        }
    }
}

fn algorithm<R: Read + Seek>(
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    code.push(W::I32Const(kind));
    text(1, false, linker, code)?;
    code.push(W::Call(linker.import(Import::XmlDsigAlgorithm)));
    fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
    code.push(W::Else);
    super::xml_spec::check_algorithm(kind, linker, code);
    code.push(W::End);
    let class = match kind {
        ds::SIGNATURE_ALGORITHM => XmlMethodImpl,
        ds::CANONICAL_ALGORITHM => XmlCanonicalImpl,
        _ => XmlTransformImpl,
    };
    code.extend([W::LocalGet(1), W::LocalGet(2), W::StructNew(instance(class, linker))]);
    Ok(vec![])
}

fn text<R: Read + Seek>(
    local: u32,
    nullable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[C")?;
    if nullable {
        code.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(RefType {
                nullable: true,
                heap_type: HeapType::Concrete(array),
            }))),
            NONE,
            W::Else,
        ]);
    }
    code.extend(standard::text(local, linker.runtime_string(), array));
    if nullable {
        code.push(W::End);
    }
    Ok(())
}

fn nullable_bytes<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::RefCastNullable(HeapType::Concrete(linker.classes.load("[B")?)),
    ]);
    Ok(())
}

fn method_text<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(local, linker, code);
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Crypto(AlgorithmMethod),
            "getAlgorithm",
            GET_STRING,
            linker,
        )?),
    ]);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    Ok(())
}

fn list_array<R: Read + Seek>(
    local: u32,
    nullable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = HeapType::Concrete(linker.classes.load("[Ljava/lang/Object;")?);
    if nullable {
        code.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(RefType {
                nullable: true,
                heap_type: array,
            }))),
            NONE,
            W::Else,
        ]);
    } else {
        nonnull(local, linker, code);
    }
    code.extend([
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Collections(Collection::List),
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        W::RefCastNonNull(array),
    ]);
    if nullable {
        code.push(W::End);
    }
    Ok(())
}

fn reference<R: Read + Seek>(
    arity: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if arity == 2 {
        nonnull(6, linker, code);
    }
    let result = match arity {
        0 => 3,
        1 => 6,
        _ => 7,
    };
    text(1, true, linker, code)?;
    method_text(2, linker, code)?;
    if arity != 0 {
        list_array(3, true, linker, code)?;
        text(4, true, linker, code)?;
        text(5, true, linker, code)?;
    } else {
        code.extend([NONE, NONE, NONE]);
    }
    if arity == 2 {
        nullable_bytes(6, linker, code)?;
    } else {
        code.push(NONE);
    }
    code.extend([
        W::Call(linker.import(Import::XmlDsigReference)),
        W::LocalSet(result),
    ]);
    fail_if(ARGUMENT, linker, code);
    code.extend([
        W::LocalGet(result),
        NONE,
        W::I32Const(0),
        W::StructNew(instance(XmlReferenceImpl, linker)),
    ]);
    Ok(vec![EXTERN])
}

fn signed_info<R: Read + Seek>(
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let result = if named { 5 } else { 4 };
    // The native SignedInfo encoding currently carries algorithm URIs only.
    for (arg, interface) in [(1, XmlCanonical), (2, XmlMethod)] {
        code.extend([
            W::LocalGet(arg),
            W::Call(virtual_call(Builtin::Crypto(interface), "getParameterSpec", GET_PARAM, linker)?),
            W::RefIsNull, W::I32Eqz,
        ]);
        fail_if(UNSUPPORTED, linker, code);
    }
    method_text(1, linker, code)?;
    method_text(2, linker, code)?;
    list_array(3, false, linker, code)?;
    code.extend([W::LocalTee(3), cast(linker.classes.load("[Ljava/lang/Object;")?)]);
    if named {
        text(4, true, linker, code)?;
    } else {
        code.push(NONE);
    }
    code.extend([
        W::Call(linker.import(Import::XmlDsigInfo)),
        W::LocalSet(result),
    ]);
    fail_if(ARGUMENT, linker, code);
    code.extend([
        W::LocalGet(result),
        W::LocalGet(3),
        W::StructNew(instance(XmlInfoImpl, linker)),
    ]);
    Ok(vec![EXTERN])
}

fn new_signature<R: Read + Seek>(
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    if named {
        code.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        list_array(3, false, linker, code)?;
        code.push(W::ArrayLen);
        fail_if(UNSUPPORTED, linker, code);
        code.push(W::End);
    }
    let info = instance(XmlInfoImpl, linker);
    field(info, 0, 1, code);
    code.push(W::RefAsNonNull);
    if named {
        text(4, true, linker, code)?;
        text(5, true, linker, code)?;
    } else {
        code.extend([NONE, NONE]);
    }
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Result(EXTERN)),
        NO_HANDLE,
        W::Else,
    ]);
    field(instance(XmlKeyInfoImpl, linker), 0, 2, code);
    code.push(W::End);
    code.extend([
        W::Call(linker.import(Import::XmlDsigNew)),
        NONE,
        W::LocalGet(1),
        W::StructNew(instance(XmlSignatureImpl, linker)),
    ]);
    Ok(vec![])
}

fn node_handle<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker
        .classes
        .load_builtin(Builtin::Document(documents::Class::NodeImpl));
    field(class, doc::DOM_HANDLE_FIELD as u32, local, code);
    code.push(W::RefAsNonNull);
}

fn read_signature<R: Read + Seek>(
    structure: bool,
    key_info: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let context = instance(
        if structure {
            XmlDomStructure
        } else {
            XmlDomVerify
        },
        linker,
    );
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(context)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::ClassCastException, linker, code);
    field(context, if structure { 0 } else { NODE }, 1, code);
    code.push(W::LocalSet(2));
    node_handle(2, linker, code);
    if key_info {
        code.extend([
            W::Call(linker.import(Import::XmlDsigReadKeyInfo)),
            W::LocalTee(3),
            W::RefIsNull,
        ]);
    } else {
        code.extend([W::Call(linker.import(Import::XmlDsigRead)), W::LocalSet(3)]);
    }
    fail_if(MARSHAL, linker, code);
    let implementation = if key_info {
        XmlKeyInfoImpl
    } else {
        XmlSignatureImpl
    };
    code.push(W::LocalGet(3));
    if !key_info { code.extend([NONE, NONE]); }
    code.push(W::StructNew(instance(implementation, linker)));
    Ok(vec![PAYLOAD, EXTERN])
}

fn context_init<R: Read + Seek>(
    class: u32,
    owner: Class,
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    let base = linker.classes.load_builtin(Builtin::Crypto(XmlDomContext));
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instance(XmlKeySelector, linker))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::StructNew(instance(XmlSingletonSelector, linker)),
        W::LocalSet(1),
        W::End,
    ]);
    set_field(base, KEY, [W::LocalGet(1)], code);
    set_field(class, NODE, [W::LocalGet(2)], code);
    if owner == XmlDomSign && next {
        nonnull(3, linker, code);
        set_field(class, NEXT, [W::LocalGet(3)], code);
    }
    Ok(vec![])
}

fn register_id<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    nonnull(3, linker, code);
    field(class, IDS, 0, code);
    node_handle(1, linker, code);
    text(2, true, linker, code)?;
    text(3, false, linker, code)?;
    code.extend([W::Call(linker.import(Import::XmlDsigId)), W::LocalSet(4)]);
    fail_if(ARGUMENT, linker, code);
    set_field(class, IDS, [W::LocalGet(4)], code);
    register_element(class, linker, code)?;
    Ok(vec![EXTERN])
}

fn run<R: Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let signing = operation == ds::SIGN;
    let context = instance(if signing { XmlDomSign } else { XmlDomVerify }, linker);
    let base = linker.classes.load_builtin(Builtin::Crypto(XmlDomContext));
    nonnull(1, linker, code);
    field(context, NODE, 1, code);
    code.push(W::LocalSet(2));
    results::operation(operation, linker, code)?;
    native(class, code);
    node_handle(2, linker, code);
    if signing {
        field(context, NEXT, 1, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(EXTERN)),
            NO_HANDLE,
            W::Else,
        ]);
        node_handle(2, linker, code);
        code.push(W::End);
    } else {
        code.push(NO_HANDLE);
    }
    signature_prefix(base, linker, code)?;
    code.push(W::LocalSet(2));
    text(2, true, linker, code)?;
    if operation == ds::VERIFY_REFERENCE {
        code.push(NONE);
    } else {
        selected_key(class, base, signing, operation != ds::VERIFY_VALUE, linker, code)?;
        let key_type = linker.classes.load_builtin(Builtin::Crypto(if signing {
            PrivateKey
        } else {
            PublicKey
        }));
        code.push(W::LocalTee(2));
        linker.type_test(key_type, code);
        code.push(W::I32Eqz);
        fail_if(SIGNATURE, linker, code);
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Crypto(Key),
                "getEncoded",
                "()[B",
                linker,
            )?),
            W::LocalSet(2),
        ]);
        nullable_bytes(2, linker, code)?;
    }
    field(base, IDS, 1, code);
    if signing {
        applied::inputs(class, linker, code)?;
    }
    code.extend([W::Call(linker.import(Import::XmlDsigRun)), W::LocalSet(3)]);
    fail_if(SIGNATURE, linker, code);
    if !signing {
        code.push(W::LocalGet(3));
    }
    let mut locals = vec![PAYLOAD, ValType::I32, EXTERN, PAYLOAD];
    if signing {
        locals.extend([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, EXTERN, ValType::I32]);
    }
    Ok(locals)
}

fn array_template<R: Read + Seek>(
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(descriptor)?),
    ]);
    Ok(())
}

fn read_text<R: Read + Seek>(
    class: u32,
    field: i32,
    index: W<'static>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    native(class, code);
    code.extend([W::I32Const(field), index]);
    array_template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::XmlDsigText)),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NONE,
        W::Else,
        W::LocalGet(result),
        W::StructNew(linker.runtime_string()),
        W::End,
    ]);
    Ok(())
}

fn read_list<R: Read + Seek>(
    class: u32,
    field: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    native(class, code);
    code.extend([
        W::I32Const(field),
        W::Call(linker.import(Import::XmlDsigCount)),
        W::LocalTee(1),
        W::ArrayNewDefault(array),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(1),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(3),
    ]);
    if field == ds::REFERENCES {
        native(class, code);
        code.extend([
            W::I32Const(field),
            W::LocalGet(3),
            W::Call(linker.import(Import::XmlDsigPart)),
            NONE,
            W::I32Const(0),
            W::StructNew(instance(XmlReferenceImpl, linker)),
        ]);
    } else if field == ds::KEY_VALUES || field == ds::X509_ENTRIES {
        key_list_item(class, linker, code)?;
    } else {
        read_text(class, ds::CANONICAL_URI, W::LocalGet(3), 4, linker, code)?;
        code.extend([NONE, W::StructNew(instance(XmlTransformImpl, linker))]);
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.push(W::LocalGet(2));
        Ok(())
    })?;
    let mut locals = vec![ValType::I32, PAYLOAD, ValType::I32, PAYLOAD];
    if field == ds::KEY_VALUES || field == ds::X509_ENTRIES {
        locals.extend([EXTERN, PAYLOAD, ValType::I32]);
    }
    Ok(locals)
}

fn key_list_item<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    native(class, code);
    code.push(W::LocalGet(3));
    array_template("[C", linker, code)?;
    array_template("[B", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::XmlDsigKeyItem)),
        W::LocalSet(6),
        W::LocalSet(4),
        W::LocalSet(5),
        W::LocalSet(7),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (kind, implementation) in [
        (ds::KEY_VALUE_ITEM, XmlKeyValueImpl),
        (ds::NAME_ITEM, XmlKeyNameImpl),
        (ds::PGP_ITEM, XmlPgpImpl),
        (ds::RETRIEVAL_ITEM, XmlRetrievalImpl),
        (ds::X509_DATA_ITEM, XmlX509DataImpl),
        (ds::CERTIFICATE_ITEM, CertificateImpl),
        (ds::CRL_ITEM, X509CrlImpl),
        (ds::ISSUER_SERIAL_ITEM, XmlIssuerSerialImpl),
    ] {
        code.extend([
            W::LocalGet(7),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(5),
        ]);
        if implementation == XmlPgpImpl { code.push(NONE); }
        code.extend([
            W::StructNew(instance(implementation, linker)),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(7),
        W::I32Const(ds::SUBJECT_ITEM),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(4),
        W::StructNew(linker.runtime_string()),
        W::Else,
        W::LocalGet(6),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn key_value<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Crypto(Key),
            "getEncoded",
            "()[B",
            linker,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
    ]);
    fail_if(Builtin::Crypto(KeyException), linker, code);
    code.extend([
        W::LocalGet(2),
        cast(linker.classes.load("[B")?),
        W::Call(linker.import(Import::XmlDsigKeyValue)),
        W::LocalTee(3),
        W::RefIsNull,
    ]);
    fail_if(Builtin::Crypto(KeyException), linker, code);
    code.extend([
        W::LocalGet(3),
        W::StructNew(instance(XmlKeyValueImpl, linker)),
    ]);
    Ok(vec![PAYLOAD, EXTERN])
}

fn key_info<R: Read + Seek>(
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let local = if named { 3 } else { 2 };
    list_array(1, false, linker, code)?;
    if named {
        text(2, true, linker, code)?;
    } else {
        code.push(NONE);
    }
    code.extend([
        W::Call(linker.import(Import::XmlDsigKeyInfo)),
        W::LocalSet(local),
    ]);
    fail_if(ARGUMENT, linker, code);
    code.extend([
        W::LocalGet(local),
        W::StructNew(instance(XmlKeyInfoImpl, linker)),
    ]);
    Ok(vec![EXTERN])
}

fn read_key_info<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native(class, code);
    code.extend([
        W::I32Const(ds::KEY_INFO),
        W::I32Const(0),
        W::Call(linker.import(Import::XmlDsigPart)),
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NONE,
        W::Else,
        W::LocalGet(local),
        W::StructNew(instance(XmlKeyInfoImpl, linker)),
        W::End,
    ]);
}

fn selected_key<R: Read + Seek>(
    signature: u32,
    context: u32,
    signing: bool,
    retain: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(context, KEY, 1, code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(instance(XmlKeySelector, linker))),
        W::If(BlockType::Result(PAYLOAD)),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.push(W::LocalGet(2));
    read_key_info(signature, 4, linker, code);
    let purpose = linker.object_constant(
        Builtin::Crypto(XmlSelectorPurpose),
        if signing { "SIGN" } else { "VERIFY" },
    );
    code.extend([
        W::Call(linker.initialize(purpose.owner)),
        W::GlobalGet(purpose.index),
    ]);
    read_text(
        signature,
        ds::SIGNATURE_URI,
        W::I32Const(0),
        5,
        linker,
        code,
    )?;
    code.extend([
        NONE,
        W::StructNew(instance(XmlMethodImpl, linker)),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Crypto(XmlKeySelector),
            "select",
            SELECT,
            linker,
        )?),
        W::LocalSet(2),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let selection_error = linker
        .classes
        .load_builtin(Builtin::Crypto(XmlKeySelectorError));
    code.push(W::LocalTee(2));
    linker.type_test(selection_error, code);
    code.push(W::If(BlockType::Empty));
    let wrapper = linker.exception(SIGNATURE);
    exceptions::wrap_cause(wrapper, 2, linker, code)?;
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    code.extend([W::LocalGet(2), W::RefIsNull]);
    fail_if(SIGNATURE, linker, code);
    if retain { set_field(signature, 1, [W::LocalGet(2)], code); }
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Crypto(XmlKeySelectorResult),
            "getKey",
            GET_KEY,
            linker,
        )?),
        W::Else,
        W::LocalGet(2),
        W::End,
    ]);
    Ok(())
}

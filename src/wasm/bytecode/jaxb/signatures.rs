//! Generic Signature attributes for the Jakarta XML Binding 4.0 API.
//! Match the erased descriptor as well as the name so bridge methods keep
//! the same raw types as the classes used at compile time.

pub(in crate::wasm::bytecode) fn class(owner: &str) -> Option<&'static str> {
    let owner = owner.strip_prefix("jakarta/xml/bind/")?;
    Some(match owner {
        "Binder" => "<XmlNode:Ljava/lang/Object;>Ljava/lang/Object;",
        "JAXBElement" => "<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/io/Serializable;",
        "annotation/DomHandler" => {
            "<ElementT:Ljava/lang/Object;ResultT::Ljavax/xml/transform/Result;>Ljava/lang/Object;"
        }
        "annotation/W3CDomHandler" => {
            "Ljava/lang/Object;Ljakarta/xml/bind/annotation/DomHandler<Lorg/w3c/dom/Element;Ljavax/xml/transform/dom/DOMResult;>;"
        }
        "annotation/XmlAccessOrder" => {
            "Ljava/lang/Enum<Ljakarta/xml/bind/annotation/XmlAccessOrder;>;"
        }
        "annotation/XmlAccessType" => {
            "Ljava/lang/Enum<Ljakarta/xml/bind/annotation/XmlAccessType;>;"
        }
        "annotation/XmlNsForm" => "Ljava/lang/Enum<Ljakarta/xml/bind/annotation/XmlNsForm;>;",
        "annotation/adapters/CollapsedStringAdapter"
        | "annotation/adapters/NormalizedStringAdapter" => {
            "Ljakarta/xml/bind/annotation/adapters/XmlAdapter<Ljava/lang/String;Ljava/lang/String;>;"
        }
        "annotation/adapters/HexBinaryAdapter" => {
            "Ljakarta/xml/bind/annotation/adapters/XmlAdapter<Ljava/lang/String;[B>;"
        }
        "annotation/adapters/XmlAdapter" => {
            "<ValueType:Ljava/lang/Object;BoundType:Ljava/lang/Object;>Ljava/lang/Object;"
        }
        _ => return None,
    })
}

pub(in crate::wasm::bytecode) fn method(
    owner: &str,
    name: &str,
    desc: &str,
) -> Option<&'static str> {
    let owner = owner.strip_prefix("jakarta/xml/bind/")?;
    let owner = match owner {
        "helpers/AbstractUnmarshallerImpl" => "Unmarshaller",
        "helpers/AbstractMarshallerImpl" => "Marshaller",
        _ => owner,
    };
    Some(match (owner, name, desc) {
        ("JAXBContext", "createBinder", "()Ljakarta/xml/bind/Binder;") => {
            "()Ljakarta/xml/bind/Binder<Lorg/w3c/dom/Node;>;"
        }
        ("JAXBContext", "createBinder", "(Ljava/lang/Class;)Ljakarta/xml/bind/Binder;") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/Binder<TT;>;"
        }
        ("JAXBContext", "newInstance", "([Ljava/lang/Class;)Ljakarta/xml/bind/JAXBContext;") => {
            "([Ljava/lang/Class<*>;)Ljakarta/xml/bind/JAXBContext;"
        }
        (
            "JAXBContext" | "JAXBContextFactory",
            "newInstance" | "createContext",
            "([Ljava/lang/Class;Ljava/util/Map;)Ljakarta/xml/bind/JAXBContext;",
        ) => {
            "([Ljava/lang/Class<*>;Ljava/util/Map<Ljava/lang/String;*>;)Ljakarta/xml/bind/JAXBContext;"
        }
        (
            "JAXBContext" | "JAXBContextFactory",
            "newInstance" | "createContext",
            "(Ljava/lang/String;Ljava/lang/ClassLoader;Ljava/util/Map;)Ljakarta/xml/bind/JAXBContext;",
        ) => {
            "(Ljava/lang/String;Ljava/lang/ClassLoader;Ljava/util/Map<Ljava/lang/String;*>;)Ljakarta/xml/bind/JAXBContext;"
        }
        (
            "Binder",
            "unmarshal",
            "(Ljava/lang/Object;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;",
        ) => {
            "<T:Ljava/lang/Object;>(TXmlNode;Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/JAXBElement<TT;>;"
        }
        (
            "Binder",
            "unmarshal" | "getJAXBNode" | "updateJAXB",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ) => "(TXmlNode;)Ljava/lang/Object;",
        ("Binder", "marshal", _) => "(Ljava/lang/Object;TXmlNode;)V",
        ("Binder", "updateXML", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => {
            "(Ljava/lang/Object;TXmlNode;)TXmlNode;"
        }
        ("Binder", "updateXML" | "getXMLNode", "(Ljava/lang/Object;)Ljava/lang/Object;") => {
            "(Ljava/lang/Object;)TXmlNode;"
        }

        (
            "Unmarshaller",
            "unmarshal",
            "(Lorg/w3c/dom/Node;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;",
        ) => {
            "<T:Ljava/lang/Object;>(Lorg/w3c/dom/Node;Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/JAXBElement<TT;>;"
        }
        (
            "Unmarshaller",
            "unmarshal",
            "(Ljavax/xml/stream/XMLEventReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljavax/xml/stream/XMLEventReader;Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/JAXBElement<TT;>;"
        }
        ("JAXB", "unmarshal", super::location::FILE) => {
            "<T:Ljava/lang/Object;>(Ljava/io/File;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::location::URL) => {
            "<T:Ljava/lang/Object;>(Ljava/net/URL;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::location::URI) => {
            "<T:Ljava/lang/Object;>(Ljava/net/URI;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::location::PATH) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/String;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::convenience::INPUT) => {
            "<T:Ljava/lang/Object;>(Ljava/io/InputStream;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::convenience::READER) => {
            "<T:Ljava/lang/Object;>(Ljava/io/Reader;Ljava/lang/Class<TT;>;)TT;"
        }
        ("JAXB", "unmarshal", super::convenience::SOURCE) => {
            "<T:Ljava/lang/Object;>(Ljavax/xml/transform/Source;Ljava/lang/Class<TT;>;)TT;"
        }
        (
            "Unmarshaller",
            "unmarshal",
            "(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljavax/xml/transform/Source;Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/JAXBElement<TT;>;"
        }
        (
            "Unmarshaller",
            "unmarshal",
            "(Ljavax/xml/stream/XMLStreamReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljavax/xml/stream/XMLStreamReader;Ljava/lang/Class<TT;>;)Ljakarta/xml/bind/JAXBElement<TT;>;"
        }
        ("Marshaller" | "Unmarshaller", "setAdapter", super::adaptation::SET_ONE) => {
            "<A:Ljakarta/xml/bind/annotation/adapters/XmlAdapter<**>;>(TA;)V"
        }
        ("Marshaller" | "Unmarshaller", "setAdapter", super::adaptation::SET_KEY) => {
            "<A:Ljakarta/xml/bind/annotation/adapters/XmlAdapter<**>;>(Ljava/lang/Class<TA;>;TA;)V"
        }
        ("Marshaller" | "Unmarshaller", "getAdapter", super::adaptation::GET_KEY) => {
            "<A:Ljakarta/xml/bind/annotation/adapters/XmlAdapter<**>;>(Ljava/lang/Class<TA;>;)TA;"
        }
        (
            "JAXBElement",
            "<init>",
            "(Ljavax/xml/namespace/QName;Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/Object;)V",
        ) => "(Ljavax/xml/namespace/QName;Ljava/lang/Class<TT;>;Ljava/lang/Class<*>;TT;)V",
        (
            "JAXBElement",
            "<init>",
            "(Ljavax/xml/namespace/QName;Ljava/lang/Class;Ljava/lang/Object;)V",
        ) => "(Ljavax/xml/namespace/QName;Ljava/lang/Class<TT;>;TT;)V",
        ("JAXBElement", "getDeclaredType", "()Ljava/lang/Class;") => "()Ljava/lang/Class<TT;>;",
        ("JAXBElement", "setValue", "(Ljava/lang/Object;)V") => "(TT;)V",
        ("JAXBElement", "getValue", "()Ljava/lang/Object;") => "()TT;",
        ("JAXBElement", "getScope", "()Ljava/lang/Class;")
        | ("annotation/XmlElement", "type", "()Ljava/lang/Class;")
        | ("annotation/XmlElementDecl", "scope", "()Ljava/lang/Class;")
        | ("annotation/XmlElementRef", "type", "()Ljava/lang/Class;")
        | ("annotation/XmlEnum", "value", "()Ljava/lang/Class;")
        | ("annotation/XmlSchemaType", "type", "()Ljava/lang/Class;")
        | ("annotation/XmlType", "factoryClass", "()Ljava/lang/Class;")
        | ("annotation/adapters/XmlJavaTypeAdapter", "type", "()Ljava/lang/Class;") => {
            "()Ljava/lang/Class<*>;"
        }
        (
            "annotation/DomHandler",
            "createUnmarshaller",
            "(Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Result;",
        ) => "(Ljakarta/xml/bind/ValidationEventHandler;)TResultT;",
        (
            "annotation/DomHandler",
            "getElement",
            "(Ljavax/xml/transform/Result;)Ljava/lang/Object;",
        ) => "(TResultT;)TElementT;",
        (
            "annotation/DomHandler",
            "marshal",
            "(Ljava/lang/Object;Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Source;",
        ) => "(TElementT;Ljakarta/xml/bind/ValidationEventHandler;)Ljavax/xml/transform/Source;",
        ("annotation/XmlAnyElement", "value", "()Ljava/lang/Class;") => {
            "()Ljava/lang/Class<+Ljakarta/xml/bind/annotation/DomHandler<**>;>;"
        }
        ("annotation/XmlSeeAlso", "value", "()[Ljava/lang/Class;") => "()[Ljava/lang/Class<*>;",
        (
            "annotation/adapters/XmlAdapter",
            "unmarshal",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ) => "(TValueType;)TBoundType;",
        ("annotation/adapters/XmlAdapter", "marshal", "(Ljava/lang/Object;)Ljava/lang/Object;") => {
            "(TBoundType;)TValueType;"
        }
        ("annotation/adapters/XmlJavaTypeAdapter", "value", "()Ljava/lang/Class;") => {
            "()Ljava/lang/Class<+Ljakarta/xml/bind/annotation/adapters/XmlAdapter;>;"
        }
        _ => return None,
    })
}

pub(in crate::wasm::bytecode) fn field(owner: &str, name: &str) -> Option<&'static str> {
    let owner = owner.strip_prefix("jakarta/xml/bind/")?;
    Some(match (owner, name) {
        ("JAXBElement", "declaredType") => "Ljava/lang/Class<TT;>;",
        ("JAXBElement", "scope") => "Ljava/lang/Class<*>;",
        ("JAXBElement", "value") => "TT;",
        _ => return None,
    })
}

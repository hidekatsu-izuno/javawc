//! Index annotated classes in the deployment without loading unrelated
//! classes. Follow element descriptors transitively, including recursive types.
use super::*;
use crate::{
    java::classfile::{AnnotationValue as A, RuntimeAnnotation},
    wasm::bytecode::{
        boxing::Primitive,
        collections::{self, Class as C},
        concat::word,
        documents::Class as D,
        instant::static_call,
        streams,
    },
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Attribute,
    Element,
    Text,
}
pub(super) const XOP: &str = "http://www.w3.org/2004/08/xop/include";

pub(super) struct Property {
    pub mime: Option<String>,
    pub index: u32,
    pub access: members::Access,
    pub wires: Vec<Wire>,
    pub kind: Kind,
    pub adapter: Option<u32>,
    pub primitive: Option<crate::wasm::bytecode::boxing::Primitive>,
    pub repeated: Option<u32>,
    pub wrapper: Option<(String, String)>,
}
// Alternatives share one accessor, collection slot and optional wrapper.
pub(super) struct Wire {
    pub name: String,
    pub namespace: String,
    pub ty: String,
    pub child: Option<u32>,
}
pub(super) const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

pub(super) struct Model {
    pub type_name: String,
    pub type_namespace: String,
    related: Vec<u32>,
    pub id: u32,
    pub name: String,
    pub namespace: String,
    pub fields: Vec<Property>,
    pub root: bool,
    sources: Vec<u32>,
}
fn annotation<'a>(
    annotations: &'a [RuntimeAnnotation],
    kind: &str,
) -> Option<&'a RuntimeAnnotation> {
    annotations.iter().find(|a| {
        a.descriptor
            .strip_prefix("Ljakarta/xml/bind/annotation/")
            .and_then(|s| s.strip_suffix(';'))
            == Some(kind)
    })
}
fn text(a: Option<&RuntimeAnnotation>, key: &str, default: &str) -> String {
    if let Some(A::String(v)) = a.and_then(|a| a.elements.get(key)) {
        let s = String::from_utf16_lossy(v);
        if s != "##default" {
            return s;
        }
    }
    default.to_owned()
}
pub(super) fn root_name(name: &str) -> String {
    let short = name.rsplit(['/', '$']).next().unwrap_or(name);
    let mut chars = short.chars();
    match chars.next() {
        Some(first) if !chars.clone().next().is_some_and(char::is_uppercase) => {
            format!("{}{}", first.to_lowercase(), chars.as_str())
        }
        _ => short.to_owned(),
    }
}
// Erased field descriptors alone cannot distinguish List<String> from
// List<Bean>. Keep the JVM signature parser as the source of element types.
pub(super) fn item_type(signature: Option<&str>) -> Option<String> {
    use crate::java::classfile::signatures::{self, Argument, Type};
    let Type::Class {
        name, arguments, ..
    } = signatures::field(signature?)?
    else {
        return None;
    };
    if !matches!(
        name.as_str(),
        "java/util/List" | "java/util/ArrayList" | "java/util/Collection"
    ) {
        return None;
    }
    match arguments.as_slice() {
        [
            Argument::Exact(Type::Class {
                name, arguments, ..
            }),
        ] if arguments.is_empty() => Some(format!("L{name};")),
        [Argument::Exact(Type::Array(inner))] if **inner == Type::Primitive('B') => {
            Some("[B".into())
        }
        _ => None,
    }
}

#[derive(Default)]
struct Package {
    namespace: String,
    qualified_elements: bool,
    qualified_attributes: bool,
    access: Option<String>,
    order: Option<String>,
    adapters: Vec<RuntimeAnnotation>,
}

fn enum_name(a: Option<&RuntimeAnnotation>, key: &str) -> Option<String> {
    match a?.elements.get(key)? {
        A::Enum { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn package<'a, R: Read + Seek>(
    owner: &str,
    cache: &'a mut std::collections::HashMap<String, Package>,
    l: &mut Linker<R>,
) -> Result<&'a Package> {
    use std::collections::hash_map::Entry;
    let name = owner.rsplit_once('/').map_or("", |(package, _)| package);
    let entry = match cache.entry(name.to_owned()) {
        Entry::Occupied(e) => return Ok(e.into_mut()),
        Entry::Vacant(e) => e,
    };
    if name.is_empty() {
        return Ok(entry.insert(Package::default()));
    }
    let Some(file) = l.classes.bean_file(&format!("{name}/package-info")) else {
        return Ok(entry.insert(Package::default()));
    };
    let attrs = file.runtime_annotations(|s| s.starts_with("Ljakarta/xml/bind/annotation/"))?;
    let schema = annotation(&attrs, "XmlSchema");
    let mut adapters = vec![];
    if let Some(single) = annotation(&attrs, "adapters/XmlJavaTypeAdapter") {
        adapters.push(single.clone());
    }
    if let Some(A::Array(values)) =
        annotation(&attrs, "adapters/XmlJavaTypeAdapters").and_then(|a| a.elements.get("value"))
    {
        for v in values {
            if let A::Annotation(a) = v {
                adapters.push(a.clone());
            }
        }
    }
    Ok(entry.insert(Package {
        namespace: text(schema, "namespace", ""),
        qualified_elements: enum_name(schema, "elementFormDefault").as_deref() == Some("QUALIFIED"),
        qualified_attributes: enum_name(schema, "attributeFormDefault").as_deref()
            == Some("QUALIFIED"),
        access: enum_name(annotation(&attrs, "XmlAccessorType"), "value"),
        order: enum_name(annotation(&attrs, "XmlAccessorOrder"), "value"),
        adapters,
    }))
}

pub(super) fn models<R: Read + Seek>(l: &mut Linker<R>) -> Result<Vec<Model>> {
    let mut packages = std::collections::HashMap::new();
    let mut models = vec![];
    let mut pending = vec![];
    let mut seen = std::collections::HashSet::new();
    for name in l.classes.classpath_class_names() {
        if let Some(file) = l.classes.bean_file(&name) {
            // A class passed to newInstance can have no XML annotations.
            // Discover class literals in binding clients without linking the
            // entire deployment. Context membership remains a runtime check.
            let facade = file.referenced_classes().any(|s| s == JaxbFacade.name());
            if facade || file.referenced_classes().any(|s| s == JAXBContext.name()) {
                use crate::wasm::bytecode::decode;
                for code in file.methods.iter().filter_map(|m| m.code.as_ref()) {
                    if let Ok(ops) = decode::instructions(&file, &code.bytes) {
                        for (_, op) in ops {
                            let target = match op {
                                decode::Op::ClassLiteral { name, .. } => name,
                                decode::Op::New { name, .. } if facade => name,
                                _ => continue,
                            };
                            if !target.starts_with('[')
                                && !target.starts_with("java/")
                                && !target.starts_with("jakarta/")
                                && l.classes.bean_file(&target).is_some()
                            {
                                pending.push(target);
                            }
                        }
                    }
                }
            }
            if !file
                .runtime_annotations(|s| {
                    matches!(
                        s,
                        "Ljakarta/xml/bind/annotation/XmlRootElement;"
                            | "Ljakarta/xml/bind/annotation/XmlType;"
                            | "Ljakarta/xml/bind/annotation/XmlSeeAlso;"
                    )
                })?
                .is_empty()
            {
                pending.push(name);
            }
        }
    }
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(file) = l.classes.bean_file(&name) else {
            continue;
        };
        let annotations =
            file.runtime_annotations(|s| s.starts_with("Ljakarta/xml/bind/annotation/"))?;
        let root = annotation(&annotations, "XmlRootElement");
        let id = l.classes.load(&name)?;
        let xml_type = annotation(&annotations, "XmlType");
        let namespace = package(&name, &mut packages, l)?.namespace.clone();
        let mut related = Vec::new();
        if let Some(A::Array(values)) =
            annotation(&annotations, "XmlSeeAlso").and_then(|a| a.elements.get("value"))
        {
            for value in values {
                if let A::Class(desc) = value
                    && let Some(other) = desc.strip_prefix('L').and_then(|d| d.strip_suffix(';'))
                    && l.classes.bean_file(other).is_some()
                {
                    related.push(l.classes.load(other)?);
                    pending.push(other.to_owned());
                }
            }
        }
        let mut hierarchy = vec![];
        let mut current = Some(id);
        while let Some(owner) = current {
            let Some(decl) = l.classes.file(owner) else {
                break;
            };
            if owner != id {
                related.push(owner);
                pending.push(decl.name.clone());
            }
            hierarchy.push((owner, decl));
            current = l.classes.parent(owner);
        }
        let mut fields = vec![];
        let mut lists = 0;
        let mut inherited_mode = None;
        let mut inherited_order = None;
        let mut property_names = std::collections::HashSet::new();
        for (level, (owner, decl)) in hierarchy.into_iter().rev().enumerate() {
            let annotations =
                decl.runtime_annotations(|s| s.starts_with("Ljakarta/xml/bind/annotation/"))?;
            if let Some(A::Enum { name, .. }) =
                annotation(&annotations, "XmlAccessorType").and_then(|a| a.elements.get("value"))
            {
                inherited_mode = Some(name.clone());
            }
            let defaults = package(&decl.name, &mut packages, l)?;
            let access = inherited_mode
                .as_deref()
                .or(defaults.access.as_deref())
                .unwrap_or("PUBLIC_MEMBER");
            if let Some(order) = annotation(&annotations, "XmlAccessorOrder") {
                inherited_order =
                    Some(enum_name(Some(order), "value").unwrap_or_else(|| "UNDEFINED".into()));
            }
            let alphabetical =
                inherited_order.as_deref().or(defaults.order.as_deref()) == Some("ALPHABETICAL");
            let declared_type = annotation(&annotations, "XmlType");
            let member_ns = if text(declared_type, "name", "default").is_empty() {
                defaults.namespace.clone()
            } else {
                text(declared_type, "namespace", &defaults.namespace)
            };
            let element_ns = if defaults.qualified_elements {
                member_ns.as_str()
            } else {
                ""
            };
            let attribute_ns = if defaults.qualified_attributes {
                member_ns.as_str()
            } else {
                ""
            };
            let order: Vec<_> = match annotation(&annotations, "XmlType")
                .and_then(|a| a.elements.get("propOrder"))
            {
                Some(A::Array(items)) => items
                    .iter()
                    .filter_map(|x| match x {
                        A::String(s) => Some(String::from_utf16_lossy(s)),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            };
            let mut members = members::collect(&decl, owner, access, l)?;
            if alphabetical && order.iter().all(String::is_empty) {
                members.sort_by(|a, b| a.name.encode_utf16().cmp(b.name.encode_utf16()));
            }
            for f in members {
                let attrs = f.annotations;
                if annotation(&attrs, "XmlTransient").is_some() {
                    continue;
                }
                let (kind, attr) = if let Some(a) = annotation(&attrs, "XmlAttribute") {
                    (Kind::Attribute, Some(a))
                } else if let Some(a) = annotation(&attrs, "XmlValue") {
                    (Kind::Text, Some(a))
                } else {
                    (Kind::Element, annotation(&attrs, "XmlElement"))
                };
                let choices = annotation(&attrs, "XmlElements");
                let adapt = annotation(&attrs, "adapters/XmlJavaTypeAdapter");
                let wrap = annotation(&attrs, "XmlElementWrapper");
                let mime = annotation(&attrs, "XmlMimeType");
                let inline = annotation(&attrs, "XmlInlineBinaryData").is_some();
                if choices.is_none()
                    && attr.is_none()
                    && adapt.is_none()
                    && mime.is_none()
                    && !inline
                    && wrap.is_none()
                    && !f.implicit
                {
                    continue;
                }
                if matches!(f.access, members::Access::Methods { .. })
                    && !property_names.insert(f.name.clone())
                {
                    continue;
                }
                let rank = order
                    .iter()
                    .position(|n| n == &f.name)
                    .unwrap_or(usize::MAX);
                let item = if kind == Kind::Element {
                    item_type(f.signature.as_deref())
                } else {
                    None
                };
                let adaptation::Mapping {
                    wire: ty,
                    adapter,
                    repeated,
                } = adaptation::resolve(
                    adapt,
                    &defaults.adapters,
                    &f.descriptor,
                    item.as_deref(),
                    l,
                )?;
                let repeated = repeated.then(|| {
                    let slot = lists;
                    lists += 1;
                    slot
                });
                let wrapper = repeated.and(wrap).map(|a| {
                    (
                        text(Some(a), "name", &f.name),
                        text(Some(a), "namespace", element_ns),
                    )
                });
                let primitive = Primitive::of(f.descriptor.as_bytes()[0]);
                let mut variants = vec![];
                if let Some(A::Array(values)) = choices.and_then(|a| a.elements.get("value")) {
                    for value in values {
                        if let A::Annotation(element) = value {
                            variants.push(Some(element));
                        }
                    }
                }
                if variants.is_empty() {
                    variants.push(attr);
                }
                let mut wires = Vec::with_capacity(variants.len());
                for element in variants {
                    let mut wire_ty = ty.clone();
                    if kind == Kind::Element
                        && adapter.is_none()
                        && primitive.is_none()
                        && let Some(A::Class(desc)) = element.and_then(|a| a.elements.get("type"))
                        && desc != "Ljakarta/xml/bind/annotation/XmlElement$DEFAULT;"
                    {
                        wire_ty = match Primitive::of(desc.as_bytes()[0]) {
                            Some(p) => format!("L{};", p.wrapper()),
                            None => desc.clone(),
                        };
                    }
                    let mut child = None;
                    if kind == Kind::Element
                        && let Some(target) =
                            wire_ty.strip_prefix('L').and_then(|t| t.strip_suffix(';'))
                        && !target.starts_with("java/")
                        && l.classes.bean_file(target).is_some()
                    {
                        child = Some(l.classes.load(target)?);
                        pending.push(target.to_owned());
                    }
                    wires.push(Wire {
                        name: text(element, "name", &f.name),
                        namespace: text(
                            element,
                            "namespace",
                            if kind == Kind::Attribute {
                                attribute_ns
                            } else {
                                element_ns
                            },
                        ),
                        ty: wire_ty,
                        child,
                    });
                }
                fields.push((
                    (level, rank),
                    Property {
                        mime: (!inline && wires.iter().any(|wire| wire.ty == "[B"))
                            .then(|| text(mime, "value", "application/octet-stream")),
                        index: fields.len() as u32,
                        access: f.access,
                        wires,
                        repeated,
                        wrapper,
                        kind,
                        adapter,
                        primitive,
                    },
                ));
            }
        }
        fields.sort_by_key(|(rank, p)| (p.kind != Kind::Attribute, *rank));
        models.push(Model {
            type_name: text(xml_type, "name", &root_name(&name)),
            type_namespace: text(xml_type, "namespace", &namespace),
            related,
            id,
            name: text(root, "name", &root_name(&name)),
            namespace: text(root, "namespace", &namespace),
            root: root.is_some(),
            sources: vec![id],
            fields: fields.into_iter().map(|(_, p)| p).collect(),
        });
    }
    // Class tests for nested beans and root elements must prefer derived types.
    models.sort_by_cached_key(|m| std::cmp::Reverse(l.classes.ancestors(m.id).count()));
    // A context also knows the classes statically reachable from its inputs.
    let positions: std::collections::HashMap<_, _> =
        models.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
    let mut seen_edges = std::collections::HashSet::new();
    for i in 0..models.len() {
        let source = models[i].id;
        let mut stack = vec![i];
        while let Some(index) = stack.pop() {
            let model = &mut models[index];
            if index != i {
                model.sources.push(source);
            }
            for child in model
                .fields
                .iter()
                .flat_map(|f| &f.wires)
                .filter_map(|w| w.child)
                .chain(model.related.iter().copied())
            {
                if seen_edges.insert((source, child)) && child != source {
                    stack.push(positions[&child]);
                }
            }
        }
    }
    Ok(models)
}

pub(super) fn allowed<R: Read + Seek>(
    class: u32,
    model: &Model,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (index, &id) in model.sources.iter().enumerate() {
        field(class, 0, 0, c);
        c.extend([
            W::Call(static_call(
                class,
                Builtin::Streams(streams::Class::Arrays),
                "asList",
                "([Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?),
            W::Call(l.class_mirror(id).1),
            W::Call(virtual_call(
                Builtin::Collections(C::List),
                "contains",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
        ]);
        if index != 0 {
            c.push(W::I32Or);
        }
    }
    Ok(())
}

use super::adaptation::{GET_KEY, SET_KEY, SET_ONE};
runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (Marshaller|Unmarshaller,"setAdapter",SET_ONE|SET_KEY)=>Op::Abstract,
    (Marshaller|Unmarshaller,"getAdapter",GET_KEY)=>Op::Abstract,
    (WriterImpl|ReaderImpl,"setAdapter",SET_ONE|SET_KEY)=>Op::Binding,
    (WriterImpl|ReaderImpl,"getAdapter",GET_KEY)=>Op::Binding,
    (JAXBContext,"<init>","()V")=>Op::Noop,
    (JAXBContext,"newInstance","([Ljava/lang/Class;)Ljakarta/xml/bind/JAXBContext;"|"([Ljava/lang/Class;Ljava/util/Map;)Ljakarta/xml/bind/JAXBContext;")=>Op::Binding,
    (JAXBContext|ContextImpl,"createMarshaller","()Ljakarta/xml/bind/Marshaller;")=>if class==JAXBContext{Op::Abstract}else{Op::Binding},
    (JAXBContext|ContextImpl,"createUnmarshaller","()Ljakarta/xml/bind/Unmarshaller;")=>if class==JAXBContext{Op::Abstract}else{Op::Binding},
    (JAXBContext|ContextImpl,"createJAXBIntrospector","()Ljakarta/xml/bind/JAXBIntrospector;")=>Op::Binding,
    (IntrospectorImpl,"isElement","(Ljava/lang/Object;)Z")=>Op::Binding,
    (IntrospectorImpl,"getElementName","(Ljava/lang/Object;)Ljavax/xml/namespace/QName;")=>Op::Binding,
}

pub(super) fn fail<R: Read + Seek>(
    class: u32,
    kind: Class,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, J(kind), "(Ljava/lang/String;)V", l)?;
    // Exception constructors need a local to retain their receiver.
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(0),
        W::Call(word(msg, l)),
        W::Call(init),
        W::LocalGet(0),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name.as_str() {
        "setAdapter" | "getAdapter" => return adaptation::registry(class, m, l, c),
        "newInstance" => {
            nonnull_with(0, Builtin::IllegalArgumentException, l, c);
            if m.descriptor.contains("Map;") {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Collections(C::Map),
                        "isEmpty",
                        "()Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                fail(
                    class,
                    JAXBException,
                    "Unsupported JAXB context property",
                    l,
                    c,
                )?;
                c.extend([W::End, W::End]);
            }
            let array = l.classes.load("[Ljava/lang/Class;")?;
            let slot = if m.descriptor.contains("Map;") { 2 } else { 1 };
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(slot),
                W::LocalGet(0),
                cast(array),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(0),
                cast(array),
                W::LocalGet(slot),
                W::ArrayGet(array),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalArgumentException),
            ));
            c.extend([
                W::End,
                W::LocalGet(slot),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(slot),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(slot),
                W::ArrayNewDefault(array),
                W::LocalTee(slot + 1),
                cast(array),
                W::I32Const(0),
                W::LocalGet(0),
                cast(array),
                W::I32Const(0),
                W::LocalGet(slot),
                W::ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: array,
                },
                W::LocalGet(slot + 1),
                W::StructNew(l.builtin_instance(J(ContextImpl))),
            ]);
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        "createMarshaller" | "createUnmarshaller" | "createJAXBIntrospector" => {
            if l.classes.builtin(class) == Some(J(JAXBContext)) {
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::UnsupportedOperationException),
                ));
                return Ok(vec![]);
            }
            field(class, 0, 0, c);
            let kind = match m.name.as_str() {
                "createMarshaller" => {
                    c.extend([W::I32Const(0), W::I32Const(0)]);
                    WriterImpl
                }
                "createUnmarshaller" => ReaderImpl,
                _ => IntrospectorImpl,
            };
            if kind != IntrospectorImpl {
                let (map, init) =
                    collections::constructor(class, Builtin::Collections(C::HashMap), "()V", l)?;
                c.extend([
                    W::StructNewDefault(map),
                    W::LocalTee(1),
                    W::Call(init),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF), // optional attachment handler
                    W::StructNewDefault(l.builtin_instance(J(DefaultValidationEventHandler))),
                    W::RefNull(NULL_REF), // optional lifecycle listener
                    W::StructNew(l.builtin_instance(J(kind))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            c.push(W::StructNew(l.builtin_instance(J(kind))));
        }
        _ => {
            let test = m.name == "isElement";
            let elem = l.classes.load_builtin(J(JAXBElement));
            c.push(W::LocalGet(1));
            l.type_test(elem, c);
            c.push(W::If(BlockType::Empty));
            if test {
                c.push(W::I32Const(1));
            } else {
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        J(JAXBElement),
                        "getName",
                        "()Ljavax/xml/namespace/QName;",
                        l,
                    )?),
                ]);
            }
            c.extend([W::Return, W::End]);
            for model in models(l)?.into_iter().filter(|m| m.root) {
                c.push(W::LocalGet(1));
                l.type_test(model.id, c);
                allowed(class, &model, l, c)?;
                c.extend([W::I32And, W::If(BlockType::Empty)]);
                if test {
                    c.push(W::I32Const(1));
                } else {
                    let (ty, init) = collections::constructor(
                        class,
                        Builtin::Document(D::XmlQualifiedName),
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        l,
                    )?;
                    c.extend([
                        W::StructNewDefault(ty),
                        W::LocalTee(2),
                        W::Call(word(&model.namespace, l)),
                        W::Call(word(&model.name, l)),
                        W::Call(init),
                        W::LocalGet(2),
                    ]);
                }
                c.extend([W::Return, W::End]);
            }
            c.push(if test {
                W::I32Const(0)
            } else {
                W::RefNull(NULL_REF)
            });
            if !test {
                return Ok(vec![PAYLOAD]);
            }
        }
    }
    Ok(vec![])
}

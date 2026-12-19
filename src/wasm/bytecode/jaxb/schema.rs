//! Build XSD fragments from the same binding models used by the reader and
//! writer. Select fragments at run time according to the context's class set.
use super::*;
use crate::wasm::bytecode::{
    collections, concat::word, documents::Class as D, instant::static_call,
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use binding::{Kind, Model, Wire};
use std::collections::BTreeSet;

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn ty(w: &Wire, models: &[Model], ns: &str) -> String {
    if let Some(child) = models.iter().find(|m| Some(m.id) == w.child) {
        if child.type_name.is_empty() {
            return "xs:anyType".into();
        }
        let prefix = if child.type_namespace.is_empty() {
            ""
        } else if child.type_namespace == ns {
            "tns:"
        } else {
            return "xs:anyType".into();
        };
        return format!("{prefix}{}", xml(&child.type_name));
    }
    let primitive = match w.ty.as_str() {
        "Z" | "Ljava/lang/Boolean;" => "boolean",
        "B" | "Ljava/lang/Byte;" => "byte",
        "S" | "Ljava/lang/Short;" => "short",
        "I" | "Ljava/lang/Integer;" => "int",
        "J" | "Ljava/lang/Long;" => "long",
        "F" | "Ljava/lang/Float;" => "float",
        "D" | "Ljava/lang/Double;" => "double",
        "[B" => "base64Binary",
        "Ljava/math/BigDecimal;" => "decimal",
        "Ljava/math/BigInteger;" => "integer",
        "Ljavax/xml/namespace/QName;" => "QName",
        _ => "string",
    };
    format!("xs:{primitive}")
}

fn body(model: &Model, models: &[Model], ns: &str) -> String {
    let mut attrs = String::new();
    let mut elements = String::new();
    let mut text = None;
    for p in &model.fields {
        let mut group = String::new();
        let multi = p.wires.len() > 1;
        let repeat = if p.repeated.is_some() {
            " maxOccurs=\"unbounded\""
        } else {
            ""
        };
        for w in &p.wires {
            let t = ty(w, models, ns);
            let name = xml(&w.name);
            let form = if !ns.is_empty() && w.namespace == ns {
                " form=\"qualified\""
            } else {
                ""
            };
            match p.kind {
                Kind::Text => text = Some(t),
                Kind::Attribute => attrs.push_str(&format!(
                    r#"<xs:attribute name="{name}" type="{t}"{form}/>"#
                )),
                Kind::Element => {
                    let opt = if multi || p.primitive.is_some() {
                        ""
                    } else {
                        " minOccurs=\"0\""
                    };
                    let max = if multi { "" } else { repeat };
                    group.push_str(&format!(
                        r#"<xs:element name="{name}" type="{t}"{form}{opt}{max}/>"#
                    ));
                }
            }
        }
        if multi {
            group = format!(r#"<xs:choice minOccurs="0"{repeat}>{group}</xs:choice>"#);
        }
        if let Some((name, _)) = &p.wrapper {
            group = format!(
                r#"<xs:element name="{}" minOccurs="0"><xs:complexType><xs:sequence>{group}</xs:sequence></xs:complexType></xs:element>"#,
                xml(name)
            );
        }
        elements.push_str(&group);
    }
    if let Some(base) = text {
        format!(
            r#"<xs:simpleContent><xs:extension base="{base}">{attrs}</xs:extension></xs:simpleContent>"#
        )
    } else {
        format!("<xs:sequence>{elements}</xs:sequence>{attrs}")
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if l.classes.builtin(class) == Some(J(JAXBContext)) {
        c.extend(exceptions::throw_new(
            l.exception(Builtin::UnsupportedOperationException),
        ));
        return Ok(vec![]);
    }
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    let models = binding::models(l)?;
    let mut namespaces = BTreeSet::new();
    for m in &models {
        if m.root {
            namespaces.insert(m.namespace.as_str());
        }
        if !m.type_name.is_empty() {
            namespaces.insert(m.type_namespace.as_str());
        }
    }
    let (reader, init) = collections::constructor(
        class,
        Builtin::Document(D::StringReader),
        "(Ljava/lang/String;)V",
        l,
    )?;
    let (source, start) = collections::constructor(
        class,
        Builtin::Document(D::StreamSource),
        "(Ljava/io/Reader;)V",
        l,
    )?;
    for ns in namespaces {
        let target = if ns.is_empty() {
            String::new()
        } else {
            format!(r#" targetNamespace="{}" xmlns:tns="{}""#, xml(ns), xml(ns))
        };
        c.extend([Call(word(&format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" version="1.0"{target}>"#),l)),Set(2),W::I32Const(0),Set(6)]);
        for m in &models {
            let mut fragment = String::new();
            if m.root && m.namespace == ns {
                let name = xml(&m.name);
                if m.type_name.is_empty() || m.type_namespace != ns {
                    fragment.push_str(&format!(r#"<xs:element name="{name}"><xs:complexType>{}</xs:complexType></xs:element>"#,body(m,&models,ns)));
                } else {
                    let prefix = if ns.is_empty() { "" } else { "tns:" };
                    fragment.push_str(&format!(
                        r#"<xs:element name="{name}" type="{prefix}{}"/>"#,
                        xml(&m.type_name)
                    ));
                }
            }
            if !m.type_name.is_empty() && m.type_namespace == ns {
                fragment.push_str(&format!(
                    r#"<xs:complexType name="{}">{}</xs:complexType>"#,
                    xml(&m.type_name),
                    body(m, &models, ns)
                ));
            }
            if fragment.is_empty() {
                continue;
            }
            binding::allowed(class, m, l, c)?;
            c.extend([
                W::If(BlockType::Empty),
                Get(2),
                Call(word(&fragment, l)),
                Call(l.concatenate_strings(2)),
                Set(2),
                W::I32Const(1),
                Set(6),
                W::End,
            ]);
        }
        c.extend([
            Get(6),
            W::If(BlockType::Empty),
            Get(1),
            Call(word(ns, l)),
            Call(word("schema", l)),
            Get(7),
            W::I32Const(1),
            W::I32Add,
            Tee(7),
            Call(static_call(
                class,
                Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
                "toString",
                "(I)Ljava/lang/String;",
                l,
            )?),
            Call(word(".xsd", l)),
            Call(l.concatenate_strings(3)),
            Call(virtual_call(
                J(SchemaOutputResolver),
                "createOutput",
                "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/transform/Result;",
                l,
            )?),
            Tee(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(reader),
            Tee(4),
            Get(2),
            Call(word("</xs:schema>", l)),
            Call(l.concatenate_strings(2)),
            Call(init),
            W::StructNewDefault(source),
            Tee(5),
            Get(4),
            Call(start),
            Call(static_call(
                class,
                Builtin::Document(D::TransformFactory),
                "newInstance",
                "()Ljavax/xml/transform/TransformerFactory;",
                l,
            )?),
            Call(virtual_call(
                Builtin::Document(D::TransformFactory),
                "newTransformer",
                "()Ljavax/xml/transform/Transformer;",
                l,
            )?),
            Get(5),
            Get(3),
            Call(virtual_call(
                Builtin::Document(D::Transformer),
                "transform",
                "(Ljavax/xml/transform/Source;Ljavax/xml/transform/Result;)V",
                l,
            )?),
            W::End,
            W::End,
        ]);
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

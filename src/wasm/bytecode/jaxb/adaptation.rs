//! Resolve the wire type from XmlAdapter<Value, Bound>. Adapter instances
//! belong to a marshaller or unmarshaller, never to the shared context.
use super::*;
use crate::java::classfile::{
    AnnotationValue, RuntimeAnnotation,
    signatures::{self as generic, Argument, Type},
};
use crate::wasm::bytecode::collections::{self, Class as C};
pub(super) const SET_ONE: &str = "(Ljakarta/xml/bind/annotation/adapters/XmlAdapter;)V";
pub(super) const SET_KEY: &str =
    "(Ljava/lang/Class;Ljakarta/xml/bind/annotation/adapters/XmlAdapter;)V";
pub(super) const GET_KEY: &str =
    "(Ljava/lang/Class;)Ljakarta/xml/bind/annotation/adapters/XmlAdapter;";
const MAP: Builtin = Builtin::Collections(C::Map);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
use crate::wasm::bytecode::Code;

const ADAPTER: &str = "Ljakarta/xml/bind/annotation/adapters/XmlJavaTypeAdapter;";
// Only erased descriptors are needed for the wire value and for deciding
// whether an adapter consumes a collection or one item at a time.
fn descriptor(
    ty: &Type,
    params: &[generic::TypeParameter],
    actual: &[Option<String>],
) -> Option<String> {
    match ty {
        Type::Class { name, .. } => Some(format!("L{name};")),
        Type::Array(t) => Some(format!("[{}", descriptor(t, params, actual)?)),
        Type::Primitive(p) => Some(p.to_string()),
        Type::Variable(name) => actual
            .get(params.iter().position(|p| &p.name == name)?)?
            .clone(),
    }
}

fn arguments<R: Read + Seek>(mut id: u32, l: &mut Linker<R>) -> Option<(String, String)> {
    let mut actual: Vec<Option<String>> = vec![];
    while l.classes.name(id) != XmlAdapter.name() {
        let file = l.classes.file(id);
        let signature = signatures::class(l.classes.name(id))
            .or_else(|| file.as_ref().and_then(|f| f.signature.as_deref()));
        let parent = l.classes.parent(id)?;
        // A concrete subclass may have no Signature attribute of its own.
        actual = if let Some(sig) = signature.and_then(generic::class) {
            let Type::Class {
                name, arguments, ..
            } = sig.parents.first()?
            else {
                return None;
            };
            if name != l.classes.name(parent) {
                return None;
            }
            arguments
                .iter()
                .map(|arg| match arg {
                    Argument::Exact(ty) => descriptor(ty, &sig.parameters, &actual),
                    _ => None,
                })
                .collect()
        } else {
            vec![]
        };
        id = parent;
    }
    Some((actual.first()?.clone()?, actual.get(1)?.clone()?))
}

pub(super) struct Mapping {
    pub wire: String,
    pub adapter: Option<u32>,
    pub repeated: bool,
}

pub(super) fn resolve<R: Read + Seek>(
    field: Option<&RuntimeAnnotation>,
    package: &[RuntimeAnnotation],
    raw: &str,
    item: Option<&str>,
    l: &mut Linker<R>,
) -> Result<Mapping> {
    let bound = item.unwrap_or(raw);
    let package_rule = package.iter().find(
        |a| matches!(a.elements.get("type"),Some(AnnotationValue::Class(t)) if t==bound || t==raw),
    );
    let mut type_rules = vec![];
    if field.is_none()
        && package_rule.is_none()
        && let Some(name) = bound.strip_prefix('L').and_then(|s| s.strip_suffix(';'))
        && !name.starts_with("java/")
        && let Some(file) = l.classes.bean_file(name)
    {
        type_rules = file.runtime_annotations(|s| s == ADAPTER)?;
    }
    let selected = field.or(package_rule).or(type_rules.first());
    let Some(AnnotationValue::Class(desc)) = selected.and_then(|a| a.elements.get("value")) else {
        return Ok(Mapping {
            wire: bound.to_owned(),
            adapter: None,
            repeated: item.is_some(),
        });
    };
    let name = desc
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .ok_or_else(|| anyhow::anyhow!("Invalid JAXB adapter {desc}"))?;
    let id = l.classes.load(name)?;
    let (wire, target) =
        arguments(id, l).unwrap_or_else(|| ("Ljava/lang/Object;".into(), bound.to_owned()));
    let whole = target == raw
        || (target == "Ljava/util/Collection;" && item.is_some())
        || (target == "Ljava/util/List;" && raw == "Ljava/util/ArrayList;");
    Ok(Mapping {
        wire,
        adapter: Some(id),
        repeated: item.is_some() && !whole,
    })
}

fn registry_field<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) {
    let slot = if l.classes.builtin(class) == Some(J(WriterImpl)) {
        3
    } else {
        1
    };
    field(class, slot, 0, c);
}

pub(super) fn registry<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    registry_field(class, l, c);
    c.push(W::LocalGet(1));
    match m.descriptor.as_str() {
        GET_KEY => c.push(W::Call(virtual_call(MAP, "get", GET, l)?)),
        SET_ONE => c.extend([
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalGet(1),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]),
        _ => c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]),
    }
    Ok(vec![])
}

// Leave the chosen adapter on the stack before its argument. The same
// erased call handles javac bridge methods and runtime-provided adapters.
pub(super) fn instance<R: Read + Seek>(
    class: u32,
    id: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let key = l.class_mirror(id).1;
    registry_field(class, l, c);
    c.extend([
        W::Call(key),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(tmp),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let ctor = if let Some(b) = l.classes.builtin(id) {
        Some(collections::constructor(class, b, "()V", l)?)
    } else if l.classes.access(id) & (ABSTRACT | INTERFACE) == 0
        && l.classes.file(id).is_some_and(|f| {
            f.methods
                .iter()
                .any(|m| m.name == "<init>" && m.descriptor == "()V")
        })
    {
        let name = l.classes.name(id).to_string();
        let ty = l.allocate(id, &name)?;
        let method = MethodRef {
            class: name,
            name: "<init>".into(),
            descriptor: "()V".into(),
        };
        c.push(W::Call(l.initialize(ty)));
        l.construct(id, &method, ty, ty)?.map(|init| (ty, init))
    } else {
        None
    };
    if let Some((ty, init)) = ctor {
        c.extend([l.new_object(ty), W::LocalTee(tmp), W::Call(init)]);
        registry_field(class, l, c);
        c.extend([
            W::Call(key),
            W::LocalGet(tmp),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]);
    } else {
        let error = if l.classes.builtin(class) == Some(J(WriterImpl)) {
            MarshalException
        } else {
            UnmarshalException
        };
        binding::fail(
            class,
            error,
            "JAXB adapter requires an instance or no-argument constructor",
            l,
            c,
        )?;
    }
    c.extend([W::End, W::LocalGet(tmp)]);
    Ok(())
}

pub(super) fn invoke<R: Read + Seek>(method: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::Call(virtual_call(J(XmlAdapter), method, GET, l)?));
    Ok(())
}

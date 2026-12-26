//! CDI BeanAttributes for lazy lookup. Reading metadata must not call the factory.
use super::*;
use std::collections::BTreeSet;

pub(super) fn default_name(class: &str, producer: Option<&MethodRef>) -> String {
    let name = match producer {
        None => class.rsplit(['/', '$']).next().unwrap_or(class),
        Some(member) if !member.descriptor.starts_with('(') => return member.name.clone(),
        Some(member) => {
            let name = member.name.as_str();
            let Some(property) = name
                .strip_prefix("get")
                .or_else(|| {
                    if member.descriptor.ends_with(")Z") {
                        name.strip_prefix("is")
                    } else {
                        None
                    }
                })
                .filter(|v| !v.is_empty())
            else {
                return name.into();
            };
            property
        }
    };
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first.is_uppercase() && chars.clone().next().is_some_and(char::is_uppercase) {
        return name.into();
    }
    first.to_lowercase().chain(chars).collect()
}

pub(super) fn name(
    class: &str,
    producer: Option<&MethodRef>,
    annotations: &[RuntimeAnnotation],
    meta: &[RuntimeAnnotation],
) -> Option<Vec<u16>> {
    let named = annotations
        .iter()
        .chain(meta)
        .find(|a| a.descriptor == "Ljakarta/inject/Named;");
    named.map(|a| match a.elements.get("value") {
        Some(AnnotationValue::String(s)) if !s.is_empty() => s.clone(),
        _ => default_name(class, producer).encode_utf16().collect(),
    })
}

pub(super) fn attributes<R: Read + Seek>(
    class: u32,
    producer: Option<&MethodRef>,
    annotations: &[RuntimeAnnotation],
    array: u32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<(Option<Vec<u16>>, Vec<String>, i32)> {
    let selection::Stereotypes {
        annotations: meta,
        names: stereotypes,
        ..
    } = selection::stereotype_info(annotations, l)?;
    let mut all = annotations.iter().chain(&meta);
    let name = name(l.classes.name(class), producer, annotations, &meta);
    code.push(match &name {
        Some(value) => W::Call(l.string_literal(value).1),
        None => W::RefNull(NULL_REF),
    });
    let is_alternative =
        |a: &RuntimeAnnotation| a.descriptor == "Ljakarta/enterprise/inject/Alternative;";
    // A producer can inherit its declaring bean's selection rank without
    // declaring @Alternative on the member itself.
    let alternative = all.any(is_alternative);
    code.push(W::I32Const(i32::from(alternative)));

    let mut types = BTreeSet::from([OBJECT]);
    let mut actual = Vec::new();
    let mut owner = class;
    let mut executable = None;
    let mut primitive = None;
    if let Some(member) = producer {
        owner = l.classes.load(&member.class)?;
        let (_, signature) = producer::metadata(owner, member, l)?;
        let ty = if member.descriptor.starts_with('(') {
            if let Some(method) = signature.as_deref().and_then(signatures::method) {
                // A producer can declare its own T. Use the same declaration as
                // AnnotatedMethod, including for projected generic supertypes.
                if !method.parameters.is_empty() {
                    let id = l.injection_member_id(owner, member, None)?;
                    l.generic_queries.site_parameters(id, &method.parameters);
                    executable = Some((id, false));
                }
                Some(method.result)
            } else {
                None
            }
        } else {
            signature.as_deref().and_then(signatures::field)
        };
        if let Some(Type::Class { arguments, .. }) = ty {
            actual = arguments;
        }
        let desc = member.descriptor.rsplit(')').next().unwrap_or_default();
        if desc.len() == 1 {
            primitive = Primitive::of(desc.as_bytes()[0]);
        }
    }
    let typed = annotations
        .iter()
        .find(|a| a.descriptor == "Ljakarta/enterprise/inject/Typed;");
    if let Some(typed) = typed {
        let mut include_product = false;
        if let Some(AnnotationValue::Array(values)) = typed.elements.get("value") {
            for value in values {
                let AnnotationValue::Class(desc) = value else {
                    bail!("invalid @Typed member")
                };
                let declared = selection::typed_class(class, primitive, desc, l)?;
                if primitive.is_some() && declared == class {
                    include_product = true;
                } else {
                    types.insert(declared);
                }
            }
        }
        if !include_product {
            primitive = None;
        }
    } else if primitive.is_none() && !l.classes.name(class).starts_with('[') {
        let mut current = Some(class);
        while let Some(owner) = current {
            types.insert(owner);
            types.extend(l.classes.superinterfaces(owner));
            current = l.classes.parent(owner);
        }
    }
    if typed.is_none() && primitive.is_none() && l.classes.name(class).starts_with('[') {
        types.insert(class);
    }
    let mut exposed = Vec::with_capacity(types.len());
    for &ty in &types {
        let arguments = generics::arguments(class, &actual, ty, l)?;
        exposed.push((ty, arguments.clone()));
        if arguments.is_empty() {
            code.push(W::Call(l.class_mirror(ty).1));
        } else {
            let signature = Type::Class {
                name: l.classes.name(ty).into(),
                arguments,
                owner: None,
            };
            let mut plan = std::mem::take(&mut l.generic_queries);
            let result = plan.site_type(&signature, owner, executable, l);
            l.generic_queries = plan;
            code.extend(result.with_context(|| {
                format!(
                    "invalid CDI bean type {signature:?} for {}.{}",
                    l.classes.name(owner),
                    producer.map_or("<class>", |m| m.name.as_str())
                )
            })?);
        }
    }
    if let Some(kind) = primitive {
        code.push(W::Call(l.primitive_mirror(kind).1));
    }
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: types.len() as u32 + u32::from(primitive.is_some()),
    });
    // CDI also allows a primitive producer to satisfy its wrapper type.
    if primitive.is_some() {
        exposed.push((class, vec![]));
    }
    let id = l
        .instance_types
        .register(exposed, typed.is_some() || primitive.is_some());
    Ok((name, stereotypes, id))
}

pub(super) fn mirrors<R: Read + Seek>(
    names: Vec<String>,
    array: u32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for name in &names {
        let ty = l.classes.load(name)?;
        code.push(W::Call(l.class_mirror(ty).1));
    }
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: names.len() as u32,
    });
    Ok(())
}

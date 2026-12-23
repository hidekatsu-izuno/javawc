//! Reflective type names for MXBean constructor diagnostics.
use super::*;
use crate::java::classfile::signatures::{Argument, Type};

pub(super) fn display(ty: &Type, descriptor: &str, interface: bool) -> String {
    match ty {
        Type::Class {
            name,
            arguments,
            owner,
        } if arguments.is_empty() && owner.is_none() => {
            let kind = if interface { "interface" } else { "class" };
            format!("{kind} {}", name.replace('/', "."))
        }
        Type::Array(_) if !parameterized(ty) => {
            format!("class {}", descriptor.replace('/', "."))
        }
        _ => name(ty, false),
    }
}

fn parameterized(ty: &Type) -> bool {
    match ty {
        Type::Array(inner) => parameterized(inner),
        Type::Class {
            arguments, owner, ..
        } => !arguments.is_empty() || owner.is_some(),
        Type::Variable(_) => true,
        _ => false,
    }
}

fn name(ty: &Type, mapping: bool) -> String {
    match ty {
        Type::Variable(_) if mapping => "???".into(),
        Type::Variable(value) => value.clone(),
        Type::Primitive(tag) => Primitive::of(*tag as u8).unwrap().name().to_owned(),
        Type::Array(element) => format!("{}[]", name(element, mapping)),
        Type::Class {
            name: raw,
            arguments,
            owner,
        } => {
            let mut text = if let Some(parent) = owner {
                format!(
                    "{}${}",
                    name(parent, mapping),
                    raw.rsplit('$').next().unwrap()
                )
            } else {
                raw.replace('/', ".")
            };
            if !arguments.is_empty() {
                text.push('<');
                for (i, arg) in arguments.iter().enumerate() {
                    if i != 0 {
                        text.push_str(", ");
                    }
                    match arg {
                        Argument::Exact(t) => text.push_str(&name(t, mapping)),
                        _ if mapping => text.push_str("???"),
                        Argument::Extends(t) => {
                            text.push_str(&format!("? extends {}", name(t, mapping)))
                        }
                        Argument::Super(t) => {
                            text.push_str(&format!("? super {}", name(t, mapping)))
                        }
                        Argument::Any => text.push('?'),
                    }
                }
                text.push('>');
            }
            text
        }
    }
}

// MXBean mapping uses the getter's declared generic return type. A type
// variable inherited from a generic base is not substituted by the subclass.
fn unmapped(ty: &Type) -> Option<Vec<String>> {
    let mut messages = match ty {
        Type::Variable(var) => vec![format!("Cannot map type: {var}")],
        Type::Array(component) => unmapped(component)?,
        Type::Class { arguments, .. } => arguments.iter().find_map(|arg| match arg {
            Argument::Exact(child) => unmapped(child),
            _ => None,
        })?,
        _ => return None,
    };
    messages.push(format!("Cannot convert type: {}", name(ty, true)));
    Some(messages)
}

pub(super) fn invalid_getter(getters: &properties::Properties) -> Option<Vec<String>> {
    getters
        .values()
        .filter_map(|p| p.generic.as_ref())
        .find_map(unmapped)
}

pub(super) fn validate_getters<R: Read + Seek>(error: u32, l: &mut Linker<R>, c: &mut Code) {
    for owner in properties::return_types(l) {
        if l.classes.file(owner).is_none() {
            continue;
        }
        let Some(mut messages) =
            invalid_getter(&properties::getters(&properties::hierarchy(owner, l)))
        else {
            continue;
        };
        messages.push(format!(
            "Cannot convert type: {}",
            l.classes.binary_name(owner)
        ));
        c.extend([LocalGet(0), Call(l.class_mirror(owner).1), RefEq, If(E)]);
        for (i, message) in messages.iter().enumerate() {
            let cause = if i == 0 {
                RefNull(crate::wasm::bytecode::link::NULL_REF)
            } else {
                LocalGet(1)
            };
            c.extend(exceptions::new_throwable(
                error,
                cause,
                Call(word(message, l)),
                i != 0,
            ));
            c.push(LocalSet(1));
        }
        c.extend([LocalGet(1), Throw(TAG), End]);
    }
}

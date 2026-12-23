//! MXBean reconstruction from public canonical or named constructors.
use super::*;
use crate::java::classfile::{AnnotationValue, ClassFile, Method, signatures};
use crate::wasm::bytecode::{
    boxing,
    link::{NULL_REF, native_type_name},
};

struct Candidate<'a> {
    method: &'a Method,
    names: Vec<String>,
}

// For every pair, their union must itself have a constructor. Check once
// at link time, but report failures only when the type is actually used.
fn conflict(choices: &[Candidate<'_>]) -> Option<String> {
    use std::collections::BTreeSet;
    if choices.len() < 2 {
        return None;
    }
    let mut sets = BTreeSet::new();
    for choice in choices {
        if !sets.insert(
            choice
                .names
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
        ) {
            return Some(format!(
                "More than one constructor has @ConstructorParameters or @ConstructorProperties annotation with this set of names: [{}]",
                choice.names.join(", ")
            ));
        }
    }
    for (i, left) in sets.iter().enumerate() {
        for right in sets.iter().skip(i + 1) {
            let union: BTreeSet<_> = left.union(right).copied().collect();
            if !sets.contains(&union) {
                let names = union.into_iter().collect::<Vec<_>>().join(", ");
                return Some(format!(
                    "Constructors with @ConstructorParameters or @ConstructorProperties annotation would be ambiguous for these items: [{names}]"
                ));
            }
        }
    }
    None
}

fn check_parameters<R: Read + Seek>(
    l: &Linker<R>,
    file: &ClassFile,
    method: &Method,
    names: &[String],
    mechanism: &str,
    getters: &properties::Properties,
) -> Result<Option<String>> {
    let mut rest = &method.descriptor[1..];
    let mut params = Vec::new();
    while !rest.starts_with(')') {
        let input = rest;
        let name = native_type_name(&mut rest)?;
        params.push((&input[..input.len() - rest.len()], name));
    }
    let description = || {
        let mut text = format!(
            "public {}({})",
            file.name.replace('/', "."),
            params
                .iter()
                .map(|(_, ty)| ty.as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        if !method.exceptions.is_empty() {
            text.push_str(" throws ");
            text.push_str(&method.exceptions.join(",").replace('/', "."));
        }
        text
    };
    if params.len() != names.len() {
        return Ok(Some(format!(
            "Number of constructor params does not match {mechanism} annotation: {}",
            description()
        )));
    }
    let signature = method.signature.as_deref().and_then(signatures::method);
    for (index, name) in names.iter().enumerate() {
        let Some(getter) = getters.get(name) else {
            let hint = getters
                .keys()
                .find(|actual| actual.eq_ignore_ascii_case(name))
                .map(|actual| format!(" (differs only in case from property {actual})"))
                .unwrap_or_default();
            return Ok(Some(format!(
                "{mechanism} includes name {name} which does not correspond to a property{hint}: {}",
                description()
            )));
        };
        if names[..index].contains(name) {
            return Ok(Some(format!(
                "{mechanism} contains property {name} more than once: {}",
                description()
            )));
        }
        let actual_type = getter
            .generic
            .clone()
            .or_else(|| signatures::field(&getter.descriptor))
            .context("invalid MXBean getter descriptor")?;
        let expected_type = signature
            .as_ref()
            .and_then(|s| s.formals.get(index))
            .cloned()
            .or_else(|| signatures::field(params[index].0))
            .context("invalid MXBean constructor descriptor")?;
        if actual_type != expected_type {
            let display = |t: &signatures::Type, desc: &str| {
                let interface = desc
                    .strip_prefix('L')
                    .and_then(|s| s.strip_suffix(';'))
                    .is_some_and(|n| {
                        l.classes
                            .loaded(n)
                            .map(|class| l.classes.is_interface(class))
                            .or_else(|| Builtin::by_name(n).map(Builtin::is_interface))
                            .unwrap_or(false)
                    });
                type_names::display(t, desc, interface)
            };
            let actual = display(&actual_type, &getter.descriptor);
            let expected = display(&expected_type, params[index].0);
            return Ok(Some(format!(
                "{mechanism} gives property {name} of type {actual} for parameter  of type {expected}: {}",
                description()
            )));
        }
    }
    Ok(None)
}

fn candidates<'a, R: Read + Seek>(
    l: &Linker<R>,
    file: &'a ClassFile,
    getters: &properties::Properties,
) -> Result<(Vec<Candidate<'a>>, Option<String>)> {
    let release = l.classes.target_release();
    let mut choices = Vec::new();
    for method in &file.methods {
        if method.name != "<init>" || method.access & PUBLIC == 0 {
            continue;
        }
        if release >= 17
            && let Some(fields) = file.record_components()
        {
            let args: String = fields.iter().map(|f| f.descriptor.as_str()).collect();
            if method.descriptor == format!("({args})V") {
                return Ok((
                    vec![Candidate {
                        method,
                        names: fields.iter().map(|f| f.name.clone()).collect(),
                    }],
                    None,
                ));
            }
            continue;
        }
        let annotations = file.runtime_member_annotations("<init>", &method.descriptor, false)?;
        let annotation = annotations
            .iter()
            .find(|a| release >= 9 && a.descriptor == "Ljavax/management/ConstructorParameters;")
            .or_else(|| {
                annotations
                    .iter()
                    .find(|a| a.descriptor == "Ljava/beans/ConstructorProperties;")
            });
        let Some(annotation) = annotation else {
            continue;
        };
        let Some(AnnotationValue::Array(values)) = annotation.elements.get("value") else {
            continue;
        };
        let mut names = Vec::new();
        for value in values {
            let AnnotationValue::String(units) = value else {
                break;
            };
            names.push(String::from_utf16_lossy(units));
        }
        let mechanism = if annotation.descriptor == "Ljavax/management/ConstructorParameters;" {
            "@ConstructorParameters"
        } else {
            "@ConstructorProperties"
        };
        if let Some(message) = check_parameters(l, file, method, &names, mechanism, getters)? {
            return Ok((Vec::new(), Some(message)));
        }
        choices.push(Candidate { method, names });
    }
    choices.sort_by_key(|item| std::cmp::Reverse(item.names.len()));
    let message = conflict(&choices);
    Ok((choices, message))
}

pub(super) fn emit<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<usize> {
    let mut maximum = 0;
    let invalid = Builtin::by_name("java/io/InvalidObjectException").unwrap();
    for owner in properties::return_types(l) {
        let Some(file) = l.classes.file(owner) else {
            continue;
        };
        if file.access & (PUBLIC | ABSTRACT) != PUBLIC || l.classes.name(owner) != file.name {
            continue;
        }
        let hierarchy = properties::hierarchy(owner, l);
        let getters = properties::getters(&hierarchy);
        if type_names::invalid_getter(&getters).is_some() {
            continue;
        }
        let (choices, problem) = candidates(l, &file, &getters)?;
        if let Some(message) = problem {
            c.extend([LocalGet(PROP), Call(l.class_mirror(owner).1), RefEq, If(E)]);
            exceptions::throw_new_with_message(l.exception(invalid), Call(word(&message, l)), c);
            c.push(End);
            continue;
        }
        if choices.is_empty() {
            properties::setters(id, owner, &hierarchy, &getters, l, c)?;
            continue;
        }
        let data = l.classes.load_builtin(INFO);
        let get = virtual_call(INFO, "get", "(Ljava/lang/String;)Ljava/lang/Object;", l)?;
        let contains = virtual_call(INFO, "containsKey", "(Ljava/lang/String;)Z", l)?;
        c.extend([
            LocalGet(PROP),
            Call(l.class_mirror(owner).1),
            RefEq,
            If(E),
            LocalGet(NAME),
        ]);
        l.checked_cast(data, OTHER, c);
        c.push(LocalSet(NAME));
        l.reflect_allocate(owner)?;
        let target = l.classes.binary_name(owner);
        for choice in choices {
            let method = MethodRef {
                class: file.name.clone(),
                name: "<init>".into(),
                descriptor: choice.method.descriptor.clone(),
            };
            let Some(init) = l.construct(id, &method, owner, owner)? else {
                continue;
            };
            maximum = maximum.max(choice.names.len());
            c.push(Block(E));
            for key in &choice.names {
                c.extend([
                    LocalGet(NAME),
                    Call(word(key, l)),
                    Call(contains),
                    I32Eqz,
                    BrIf(0),
                ]);
            }
            // Convert before entering the constructor catch. A failing nested
            // conversion is not an InvocationTargetException.
            let mut args = &method.descriptor[1..];
            let generic = choice
                .method
                .signature
                .as_deref()
                .and_then(signatures::method);
            let mut call = Vec::new();
            for (index, key) in choice.names.iter().enumerate() {
                let slot = KEY + 1 + index as u32;
                c.extend([LocalGet(NAME), Call(word(key, l)), Call(get)]);
                let ty = generic.as_ref().and_then(|s| s.formals.get(index));
                if let Some(wrapper) = properties::argument(
                    owner,
                    &mut args,
                    ty,
                    &format!("Exception constructing {target}"),
                    l,
                    c,
                )? {
                    call.extend(boxing::load_value(wrapper, slot));
                } else {
                    call.push(LocalGet(slot));
                }
                c.push(LocalSet(slot));
            }
            c.push(Call(l.initialize(owner)));
            exceptions::open_catch(c);
            c.extend([l.new_object(owner), LocalTee(OUTPUT)]);
            c.extend(call);
            c.extend([Call(init), LocalGet(OUTPUT), Return]);
            exceptions::close_catch(c);
            c.push(LocalSet(OTHER));
            c.extend(exceptions::new_throwable(
                l.exception(Builtin::InvocationTargetException),
                LocalGet(OTHER),
                RefNull(NULL_REF),
                true,
            ));
            c.push(LocalSet(OTHER));
            c.extend(exceptions::new_throwable(
                l.exception(invalid),
                LocalGet(OTHER),
                Call(word(&format!("Exception constructing {target}"), l)),
                true,
            ));
            c.extend([Throw(TAG), End]);
        }
        let prefix = if file.record_components().is_some() {
            "No constructor has this set of items: "
        } else {
            "No constructor has either @ConstructorParameters or @ConstructorProperties annotation for this set of items: "
        };
        c.extend([
            Call(word(prefix, l)),
            LocalGet(NAME),
            Call(virtual_call(
                INFO,
                "getCompositeType",
                "()Ljavax/management/openmbean/CompositeType;",
                l,
            )?),
            Call(virtual_call(
                builtin(CompositeType),
                "keySet",
                "()Ljava/util/Set;",
                l,
            )?),
            Call(virtual_call(Builtin::Object, "toString", TEXT, l)?),
            Call(l.concatenate_strings(2)),
            LocalSet(OTHER),
        ]);
        exceptions::throw_new_with_message(l.exception(invalid), LocalGet(OTHER), c);
        c.push(End);
    }
    Ok(maximum)
}

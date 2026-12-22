//! Resolve literal deployment entries without consulting host properties or opening a JNDI provider.
use super::*;
use crate::java::classfile::{ClassFile, ENUM};
use crate::wasm::{bytecode::concat::word, http::Environment};

fn property(method: &str) -> Option<String> {
    let suffix = method.strip_prefix("set")?;
    let mut chars = suffix.chars();
    let first = chars.next()?;
    if first.is_uppercase() && chars.clone().next().is_some_and(char::is_uppercase) {
        return Some(suffix.into());
    }
    Some(first.to_lowercase().chain(chars).collect())
}

fn attribute(a: &RuntimeAnnotation, name: &str) -> Result<Option<String>> {
    match a.elements.get(name) {
        None => Ok(None),
        Some(AnnotationValue::String(v)) if v.is_empty() => Ok(None),
        Some(AnnotationValue::String(v)) => Ok(Some(String::from_utf16(v)?)),
        _ => bail!("invalid @Resource {name}"),
    }
}

pub(super) fn binding<R: Read + Seek>(
    owner: u32,
    file: &ClassFile,
    member: &str,
    descriptor: &str,
    annotations: &[RuntimeAnnotation],
    l: &mut Linker<R>,
) -> Result<Option<Vec<W<'static>>>> {
    let env = &l.bean_discovery.environment;
    if env.entries.is_empty() {
        return Ok(None);
    }
    let annotation = annotations.iter().find(|a| {
        matches!(
            a.descriptor.as_str(),
            "Ljakarta/annotation/Resource;" | "Ljavax/annotation/Resource;"
        )
    });
    let targets = env.targets.get(&file.name);
    if annotation.is_none() && targets.is_none() {
        return Ok(None);
    }
    let method = descriptor.starts_with('(');
    let prop = if method {
        let Some(p) = property(member) else {
            return Ok(None);
        };
        p
    } else {
        member.to_owned()
    };
    let target = targets.and_then(|t| t.get(&prop));
    let default_name = format!("{}/{}", file.name.replace('/', "."), prop);
    let name = if let Some(target) = target {
        // XML injection-target names a JavaBeans property in preference to its backing field.
        if !method
            && annotation.is_none()
            && file.methods.iter().any(|m| {
                m.access & STATIC == 0
                    && property(&m.name).as_deref() == Some(&prop)
                    && m.descriptor.ends_with(")V")
            })
        {
            return Ok(None);
        }
        target.clone()
    } else if let Some(a) = annotation {
        let local = attribute(a, "name")?.unwrap_or(default_name);
        if env.entries.contains_key(Environment::relative(&local)) {
            local
        } else {
            attribute(a, "lookup")?.unwrap_or(local)
        }
    } else {
        return Ok(None);
    };
    let Some((declared, value)) = resolve(env, &name) else {
        return Ok(None);
    };
    let mut desc = if method {
        descriptor
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(")V"))
            .context("invalid resource setter")?
    } else {
        descriptor
    };
    let site = InjectionType::read(&mut desc, l)?;
    ensure!(
        desc.is_empty(),
        "invalid resource target {}.{member}",
        file.name
    );
    let annotation_type = annotation.and_then(|a| match a.elements.get("type") {
        Some(AnnotationValue::Class(ty)) if ty != "Ljava/lang/Object;" => {
            ty.strip_prefix('L')?.strip_suffix(';')
        }
        _ => None,
    });
    let ty = declared
        .as_deref()
        .or(annotation_type)
        .unwrap_or(l.classes.name(site.class))
        .to_owned();
    let class = l.classes.load(&ty)?;
    ensure!(
        l.classes.is_assignable(class, site.class),
        "incompatible env-entry {name} of type {ty} for {}.{member}",
        file.name
    );
    if declared.is_none() {
        if let Some(entry) = l
            .bean_discovery
            .environment
            .entries
            .get_mut(Environment::relative(&name))
        {
            entry.ty = Some(ty.clone());
        }
    }
    let mut code = literal(owner, &name, ty, &value, l)?;
    if let Some(primitive) = site.unbox {
        code.push(W::Call(l.unbox_injection(primitive)));
    }
    Ok(Some(code))
}

// Resolve each alias once, before linking injection sites or JNDI calls.
// Keep the literal on the terminal entry so listing names need not
// initialize the class of a value and aliases see inferred target types.
pub(in crate::wasm::bytecode::servlet::deployment) fn prepare<R: Read + Seek>(
    env: &mut Environment,
    l: &mut Linker<R>,
) -> Result<()> {
    use std::collections::{HashMap, HashSet};
    let mut resolved = HashMap::new();
    let mut visiting = HashSet::new();
    let mut chain = Vec::new();
    for (name, entry) in &env.entries {
        if entry.lookup.is_none() || resolved.contains_key(name.as_str()) {
            continue;
        }
        let mut key = name.as_str();
        let (target, mut ty) = loop {
            if let Some(&binding) = resolved.get(key) {
                break binding;
            }
            let Some(entry) = env.entries.get(key) else {
                break (key, None);
            };
            let Some(next) = entry.lookup.as_deref() else {
                break (key, entry.ty.as_deref());
            };
            ensure!(visiting.insert(key), "cyclic env-entry lookup for {name}");
            chain.push(key);
            key = next;
        };
        let assigned = env.entries.get(target).is_some_and(|e| e.value.is_some());
        while let Some(alias) = chain.pop() {
            if let Some(expected) = env.entries[alias].ty.as_deref() {
                if let Some(actual) = ty {
                    if assigned && actual != expected {
                        let from = l.classes.load(actual)?;
                        let to = l.classes.load(expected)?;
                        ensure!(
                            l.classes.is_assignable(from, to),
                            "incompatible env-entry {alias}: expected {expected}, found {actual}"
                        );
                    }
                } else {
                    ty = Some(expected);
                }
            }
            resolved.insert(alias, (target, ty));
        }
        visiting.clear();
    }
    let aliases = resolved.into_iter().map(|(alias, (target, ty))| {
        (alias.to_owned(), target.to_owned(), ty.map(str::to_owned))
    }).collect::<Vec<_>>();
    for (alias, target, ty) in aliases {
        let entry = env.entries.get_mut(&alias).expect("existing env-entry");
        entry.lookup = Some(target);
        entry.ty = ty;
    }
    Ok(())
}

pub(in crate::wasm::bytecode) fn resolve(
    env: &Environment,
    name: &str,
) -> Option<(Option<String>, String)> {
    let entry = env.entries.get(Environment::relative(name))?;
    let target = match &entry.lookup {
        Some(key) => env.entries.get(key)?,
        None => entry,
    };
    Some((target.ty.as_ref().or(entry.ty.as_ref()).cloned(), target.value.clone()?))
}

pub(in crate::wasm::bytecode) fn literal<R: Read + Seek>(
    owner: u32,
    name: &str,
    ty: String,
    value: &str,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let class = l.classes.load(&ty)?;
    let mut code = Vec::new();
    match ty.as_str() {
        "java/lang/String" => code.push(W::Call(word(value, l))),
        "java/lang/Class" => {
            let represented = l.classes.load(&value.replace('.', "/"))?;
            code.push(W::Call(l.class_mirror(represented).1));
        }
        _ => {
            let descriptor = if ty == "java/lang/Character" {
                let mut chars = value.encode_utf16();
                let ch = chars.next().context("empty Character env-entry")?;
                ensure!(chars.next().is_none(), "invalid Character env-entry {name}");
                code.push(W::I32Const(i32::from(ch)));
                Primitive::Char.factory_descriptor()
            } else {
                ensure!(
                    Primitive::VALUES.iter().any(|p| p.wrapper() == ty)
                        || l.classes.access(class) & ENUM != 0,
                    "unsupported env-entry type {ty}"
                );
                code.push(W::Call(word(value, l)));
                format!("(Ljava/lang/String;)L{ty};")
            };
            code.push(W::Call(l.call(
                owner,
                &MethodRef {
                    class: ty,
                    name: "valueOf".into(),
                    descriptor,
                },
                false,
            )?));
        }
    }
    Ok(code)
}

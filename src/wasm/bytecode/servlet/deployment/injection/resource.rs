//! Resolve WAR-local resources without consulting host properties or opening a JNDI provider.
use super::*;
use crate::java::classfile::{ClassFile, ENUM};
use crate::wasm::{bytecode::concat::word, http::Environment};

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
        let Some(p) = Environment::property(member) else {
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
                    && Environment::property(&m.name).as_deref() == Some(&prop)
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
        // EE 11 §5.4 leaves an unspecified environment value untouched.
        // A lookup or a required connection factory must instead fail at
        // component creation. Never fall back to a host naming service.
        let key = Environment::relative(&name);
        let lookup = annotation
            .map(|a| attribute(a, "lookup"))
            .transpose()?
            .flatten();
        let data_source = matches!(
            descriptor,
            "Ljavax/sql/DataSource;" | "(Ljavax/sql/DataSource;)V"
        ) || annotation.is_some_and(|a| {
            matches!(a.elements.get("type"),
                Some(AnnotationValue::Class(ty)) if ty == "Ljavax/sql/DataSource;")
        });
        if data_source
            || lookup.is_some()
            || env.unresolved.contains(key)
            || env.entries.get(key).is_some_and(|e| e.lookup.is_some())
        {
            use crate::wasm::bytecode::naming::Class::NameNotFoundException;
            let error = l.exception(Builtin::Naming(NameNotFoundException));
            return Ok(Some(exceptions::throw_new(error).to_vec()));
        }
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
    let mut code = emit_binding(owner, &name, ty, &value, l)?;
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
    for name in env.sources.keys() {
        l.deployment_source(name);
    }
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
        let assigned = env.sources.contains_key(target)
            || env.entries.get(target).is_some_and(|e| e.value.is_some());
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
    let aliases = resolved
        .into_iter()
        .map(|(alias, (target, ty))| (alias.to_owned(), target.to_owned(), ty.map(str::to_owned)))
        .collect::<Vec<_>>();
    for (alias, target, ty) in aliases {
        // Keep external references out of the WAR-local context. The
        // canonical target is always the last name in the lookup chain.
        if !env.entries.contains_key(&target) && env.entries[&alias].annotation_only {
            env.unresolved.insert(alias.clone());
            env.entries.remove(&alias);
            continue;
        }
        let entry = env.entries.get_mut(&alias).expect("existing env-entry");
        entry.lookup = Some(target);
        entry.ty = ty;
    }
    Ok(())
}

pub(in crate::wasm::bytecode) enum Binding {
    Literal(String),
    DataSource(String),
}

pub(in crate::wasm::bytecode) fn resolve(
    env: &Environment,
    name: &str,
) -> Option<(Option<String>, Binding)> {
    let key = Environment::relative(name);
    let entry = env.entries.get(key)?;
    let canonical = entry.lookup.as_deref().unwrap_or(key);
    if env.sources.contains_key(canonical) {
        return Some((
            Some("javax/sql/DataSource".into()),
            Binding::DataSource(canonical.into()),
        ));
    }
    let target = match &entry.lookup {
        Some(key) => env.entries.get(key)?,
        None => entry,
    };
    Some((
        target.ty.as_ref().or(entry.ty.as_ref()).cloned(),
        Binding::Literal(target.value.clone()?),
    ))
}

pub(in crate::wasm::bytecode) fn emit_binding<R: Read + Seek>(
    owner: u32,
    name: &str,
    ty: String,
    binding: &Binding,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let value = match binding {
        Binding::Literal(value) => value.as_str(),
        Binding::DataSource(key) => return Ok(vec![W::Call(l.deployment_source(key))]),
    };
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

// The linker wraps this helper in a guest monitor. Publish only after all
// setters succeed, and let a later lookup retry after a Java exception.
pub(in crate::wasm::bytecode) fn source<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
) -> Result<Body> {
    use crate::java::classfile::PUBLIC;
    use crate::wasm::bytecode::{exceptions, exceptions::PAYLOAD};
    use wasm_encoder::BlockType;
    let mut settings = l.bean_discovery.environment.sources[name].clone();
    let implementation = settings
        .remove("className")
        .context("missing data-source class")?
        .trim()
        .replace('.', "/");
    // Check archive metadata before linking. XADataSource itself need not be
    // available in the guest for us to reject an indirect implementation.
    let mut pending = vec![implementation.clone()];
    let mut seen = std::collections::HashSet::new();
    while let Some(ty) = pending.pop() {
        ensure!(
            ty != "javax/sql/XADataSource",
            "XA data-source {name} is unsupported"
        );
        if seen.insert(ty.clone())
            && let Some(file) = l.classes.bean_file(&ty)
        {
            pending.extend(file.super_class.iter().chain(&file.interfaces).cloned());
        }
    }
    let api = l.classes.load("javax/sql/DataSource")?;
    let class = l.allocate(api, &implementation)?;
    ensure!(
        l.classes.is_assignable(class, api),
        "data-source {name} requires a javax.sql.DataSource implementation"
    );
    let mut parent = Some(class);
    let mut methods = Vec::new();
    while let Some(id) = parent {
        if let Some(file) = l.classes.file(id) {
            if id == class {
                ensure!(
                    file.access & PUBLIC != 0
                        && file.methods.iter().any(|m| m.name == "<init>"
                            && m.descriptor == "()V"
                            && m.access & PUBLIC != 0),
                    "data-source {name} requires a public no-argument constructor"
                );
            }
            methods.push(file);
        }
        parent = l.classes.parent(id);
    }
    let ctor = l
        .construct(
            class,
            &MethodRef {
                class: implementation.clone(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            class,
            class,
        )?
        .context("data-source constructor")?;
    let cache = l.global(Value::Ref(class));
    let busy = l.global(Value::Int);
    let mut code = vec![
        W::GlobalGet(cache),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(cache),
        W::Return,
        W::End,
        W::GlobalGet(busy),
        W::If(BlockType::Empty),
    ];
    code.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalStateException),
    ));
    code.extend([W::End, W::I32Const(1), W::GlobalSet(busy)]);
    exceptions::open_catch(&mut code);
    code.extend([
        W::Call(l.initialize(class)),
        l.new_object(class),
        W::LocalTee(0),
        W::Call(ctor),
    ]);
    for (key, value) in settings {
        let mut chars = key.chars();
        let setter = if key == "url" {
            "setURL".to_owned()
        } else {
            format!(
                "set{}{}",
                chars
                    .next()
                    .context("empty data-source property")?
                    .to_uppercase(),
                chars.as_str()
            )
        };
        let mut found = None;
        for file in &methods {
            for m in &file.methods {
                if m.access & (STATIC | PUBLIC) != PUBLIC
                    || !(m.name == setter || key == "url" && m.name == "setUrl")
                {
                    continue;
                }
                let bad = || anyhow::anyhow!("invalid data-source property {key} for {name}");
                let arg = match m.descriptor.as_str() {
                    "(Ljava/lang/String;)V" => W::Call(word(&value, l)),
                    "(I)V" => W::I32Const(value.trim().parse().map_err(|_| bad())?),
                    "(J)V" => W::I64Const(value.trim().parse().map_err(|_| bad())?),
                    "(Z)V" => W::I32Const(match value.trim() {
                        "true" | "1" => 1,
                        "false" | "0" => 0,
                        _ => return Err(bad()),
                    }),
                    _ => continue,
                };
                ensure!(
                    found.is_none(),
                    "ambiguous data-source setter {key} for {name}"
                );
                found = Some((
                    MethodRef {
                        class: implementation.clone(),
                        name: m.name.clone(),
                        descriptor: m.descriptor.clone(),
                    },
                    arg,
                ));
            }
            if found.is_some() {
                break;
            }
        }
        let (method, arg) =
            found.with_context(|| format!("missing data-source setter {key} for {name}"))?;
        code.extend([
            W::LocalGet(0),
            arg,
            W::Call(l.virtual_call(class, &method, false)?.0),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::GlobalSet(cache),
        W::I32Const(0),
        W::GlobalSet(busy),
        W::GlobalGet(cache),
        W::Return,
    ]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::I32Const(0),
        W::GlobalSet(busy),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(Body::new([PAYLOAD], code))
}

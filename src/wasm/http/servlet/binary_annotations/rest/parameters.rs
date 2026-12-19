//! Resolve scalar conversions and recursive REST parameter beans at WAR compilation.
use super::*;
use crate::java::{
    classfile::FINAL,
    compiler::emit::rest::{Capture, Construction, Injection},
};

pub(super) struct Parameters<'a, F> {
    pub release: u16,
    pub opentelemetry: bool,
    pub converters: &'a mut BTreeMap<String, Converter>,
    pub variables: &'a BTreeMap<String, Capture>,
    pub path: &'a str,
    pub resolve: F,
}

fn injectable(annotations: &[RuntimeAnnotation]) -> bool {
    annotations.iter().any(|a| {
        matches!(
            a.descriptor.as_str(),
            "Ljakarta/ws/rs/QueryParam;"
                | "Ljakarta/ws/rs/HeaderParam;"
                | "Ljakarta/ws/rs/FormParam;"
                | "Ljakarta/ws/rs/PathParam;"
                | "Ljakarta/ws/rs/CookieParam;"
                | "Ljakarta/ws/rs/MatrixParam;"
                | "Ljakarta/ws/rs/BeanParam;"
                | "Ljakarta/ws/rs/core/Context;"
        )
    })
}

impl<F: FnMut(&str) -> Result<ClassFile>> Parameters<'_, F> {
    pub(super) fn bind(
        &mut self,
        ty: &str,
        param: &[RuntimeAnnotation],
        active: &mut BTreeSet<String>,
    ) -> Result<Binding> {
        let path = self.path;
        validate(param)?;
        if param
            .iter()
            .any(|a| a.descriptor == "Ljakarta/ws/rs/BeanParam;")
        {
            let owner = ty
                .strip_prefix('L')
                .and_then(|t| t.strip_suffix(';'))
                .with_context(|| format!("invalid REST bean type {ty} on {path}"))?;
            ensure!(
                active.insert(owner.to_owned()),
                "recursive REST bean {owner} on {path}"
            );
            let bean = (self.resolve)(owner)?;
            let mut parents = Vec::new();
            let mut seen = BTreeSet::from([owner.to_owned()]);
            let mut current = &bean;
            while let Some(parent) = current.super_class.as_deref() {
                if parent == "java/lang/Object" {
                    break;
                }
                ensure!(
                    seen.insert(parent.to_owned()),
                    "cyclic REST bean hierarchy {owner}"
                );
                parents.push((self.resolve)(parent)?);
                current = parents.last().unwrap();
            }
            let plan = self.construct(&bean, &parents, active)?;
            active.remove(owner);
            return Ok(Binding {
                input: Input::Bean(Box::new(plan)),
                default: None,
                converter: None,
            });
        }
        let conversion = if ty == "Ljava/lang/String;" {
            None
        } else if let Some(scalar) = Converter::scalar(ty) {
            Some(scalar)
        } else if let Some(found) = self.converters.get(ty) {
            Some(found.clone())
        } else {
            let owner = ty
                .strip_prefix('L')
                .and_then(|t| t.strip_suffix(';'))
                .with_context(|| format!("unsupported REST parameter type {ty} on {path}"))?;
            let found = if crate::wasm::bytecode::declarations::runtime_class_exists(
                self.release,
                self.opentelemetry,
                owner,
            ) {
                let platform = crate::wasm::bytecode::declarations::platform_class_by_name(
                    self.release,
                    owner,
                )
                .with_context(|| format!("missing runtime declaration for {owner}"))?;
                converter(
                    owner,
                    platform.access,
                    platform
                        .methods
                        .iter()
                        .map(|(flags, m)| (*flags, m.name.as_str(), m.descriptor.as_str())),
                )
            } else {
                let input_class = (self.resolve)(owner)?;
                converter(
                    owner,
                    input_class.access,
                    input_class
                        .methods
                        .iter()
                        .map(|m| (m.access, m.name.as_str(), m.descriptor.as_str())),
                )
            }
            .with_context(|| format!("unsupported REST parameter type {ty} on {path}"))?;
            self.converters.insert(ty.to_owned(), found.clone());
            Some(found)
        };
        let input = if let Some(key) = value(param, "Ljakarta/ws/rs/PathParam;")? {
            Input::Path(
                *self
                    .variables
                    .get(&key)
                    .with_context(|| format!("unbound path parameter {key} on {path}"))?,
            )
        } else if let Some(key) = value(param, "Ljakarta/ws/rs/QueryParam;")? {
            Input::Query(key)
        } else if let Some(key) = value(param, "Ljakarta/ws/rs/CookieParam;")? {
            Input::Cookie(key)
        } else if let Some(key) = value(param, "Ljakarta/ws/rs/FormParam;")? {
            Input::Form(key)
        } else if let Some(key) = value(param, "Ljakarta/ws/rs/HeaderParam;")? {
            Input::Header(key)
        } else {
            bail!("unsupported REST parameter on {path}")
        };
        Ok(Binding {
            input,
            default: value(param, "Ljakarta/ws/rs/DefaultValue;")?,
            converter: conversion,
        })
    }

    pub(super) fn construct(
        &mut self,
        bean: &ClassFile,
        parents: &[ClassFile],
        active: &mut BTreeSet<String>,
    ) -> Result<Construction> {
        let owner = &bean.name;
        ensure!(
            bean.access & (PUBLIC | ABSTRACT | INTERFACE) == PUBLIC,
            "invalid REST bean class {owner}"
        );
        // Choose the longest public constructor whose parameters all have
        // injection sources. Retain classfile order for equal arity.
        let mut selected = None;
        let mut arity = 0;
        for ctor in &bean.methods {
            if ctor.name != "<init>" || ctor.access & (PUBLIC | SYNTHETIC) != PUBLIC {
                continue;
            }
            let (types, _) = crate::wasm::dynamic_class::method_signature(&ctor.descriptor)
                .context("invalid REST constructor descriptor")?;
            if selected.is_some() && types.len() <= arity {
                continue;
            }
            let attrs = bean
                .runtime_parameter_annotations(&ctor.name, &ctor.descriptor)?
                .unwrap_or_default();
            if attrs.len() == types.len() && attrs.iter().all(|a| injectable(a)) {
                arity = types.len();
                selected = Some((&ctor.descriptor, types, attrs));
            }
        }
        let (descriptor, types, attrs) = selected
            .with_context(|| format!("no injectable public REST constructor for {owner}"))?;
        let mut arguments = Vec::new();
        for (ty, param) in types.into_iter().zip(attrs) {
            arguments.push(self.bind(ty, &param, active)?);
        }
        let mut members = Vec::new();
        for class in parents
            .iter()
            .rev()
            .filter(|c| c.access & INTERFACE == 0)
            .chain(std::iter::once(bean))
        {
            for field in &class.fields {
                let attrs =
                    class.runtime_member_annotations(&field.name, &field.descriptor, true)?;
                if !injectable(&attrs) {
                    continue;
                }
                ensure!(
                    class.access & PUBLIC != 0
                        && field.access & (PUBLIC | STATIC | FINAL) == PUBLIC,
                    "REST bean field {owner}.{} must be public, mutable and non-static",
                    field.name
                );
                members.push(Injection {
                    owner: class.name.clone(),
                    name: field.name.clone(),
                    descriptor: field.descriptor.clone(),
                    binding: self.bind(&field.descriptor, &attrs, active)?,
                });
            }
            for m in &class.methods {
                if m.access & SYNTHETIC != 0 {
                    continue;
                }
                let attrs = class.runtime_member_annotations(&m.name, &m.descriptor, false)?;
                if !injectable(&attrs) {
                    continue;
                }
                let (args, result) = crate::wasm::dynamic_class::method_signature(&m.descriptor)
                    .context("invalid REST bean setter descriptor")?;
                ensure!(
                    class.access & PUBLIC != 0
                        && m.access & (PUBLIC | STATIC) == PUBLIC
                        && m.name.starts_with("set")
                        && args.len() == 1
                        && result == "V",
                    "invalid REST bean setter {owner}.{}",
                    m.name
                );
                members.push(Injection {
                    owner: class.name.clone(),
                    name: m.name.clone(),
                    descriptor: m.descriptor.clone(),
                    binding: self.bind(args[0], &attrs, active)?,
                });
            }
        }
        Ok(Construction {
            class: owner.clone(),
            descriptor: descriptor.clone(),
            arguments,
            members,
        })
    }
}

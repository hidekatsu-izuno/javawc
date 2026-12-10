//! Translate ServletSecurity annotations into a host policy.

use super::*;
use crate::{
    java::classfile::{AnnotationValue, RuntimeAnnotation},
    wasm::archive_runtime::{ServletAccess, ServletSecurityPolicy},
};

const SECURITY: &str = "Ljakarta/servlet/annotation/ServletSecurity;";
const HTTP: &str = "Ljakarta/servlet/annotation/HttpConstraint;";
const HTTP_METHOD: &str = "Ljakarta/servlet/annotation/HttpMethodConstraint;";
const SEMANTIC: &str = "Ljakarta/servlet/annotation/ServletSecurity$EmptyRoleSemantic;";
const GUARANTEE: &str = "Ljakarta/servlet/annotation/ServletSecurity$TransportGuarantee;";

pub(in crate::wasm::bytecode) fn collect<R: Read + Seek>(
    deployment: &mut BinaryDeployment,
    linker: &mut Linker<R>,
) -> Result<()> {
    if deployment.deployment_annotations {
        let basic = deployment.mappings.basic.is_some();
        for (slot, registration) in deployment.servlets.iter().enumerate() {
            if let Some(policy) = registration_policy(registration, linker, basic)? {
                deployment
                    .mappings
                    .security
                    .push((i32::try_from(slot)?, policy));
            }
        }
    }
    Ok(())
}

fn registration_policy<R: Read + Seek>(
    registration: &BinaryRegistration,
    linker: &mut Linker<R>,
    basic: bool,
) -> Result<Option<ServletSecurityPolicy>> {
    let class = linker.classes.load(&registration.class.replace('.', "/"))?;
    for ancestor in linker.classes.ancestors(class) {
        let Some(file) = linker.classes.file(ancestor) else {
            continue;
        };
        let annotations = file.runtime_annotations(|descriptor| descriptor == SECURITY)?;
        if let [annotation, ..] = annotations.as_slice() {
            let policy = (annotations.len() == 1)
                .then(|| parse(annotation, basic))
                .flatten()
                .ok_or_else(|| anyhow::anyhow!(
                    "{} requires @ServletSecurity constraints that the binary Servlet runtime cannot apply",
                    registration.class,
                ))?;
            return Ok(
                (!policy.default_access.is_unrestricted() || !policy.methods.is_empty())
                    .then_some(policy),
            );
        }
    }
    Ok(None)
}

fn parse(annotation: &RuntimeAnnotation, basic: bool) -> Option<ServletSecurityPolicy> {
    let mut policy = ServletSecurityPolicy::default();
    for (name, value) in &annotation.elements {
        match (name.as_str(), value) {
            ("value", AnnotationValue::Annotation(rule)) if rule.descriptor == HTTP => {
                policy.default_access = access(rule, "value", basic)?;
            }
            ("httpMethodConstraints", AnnotationValue::Array(rules)) => {
                for rule in rules {
                    let AnnotationValue::Annotation(rule) = rule else {
                        return None;
                    };
                    let Some(AnnotationValue::String(method)) = rule.elements.get("value") else {
                        return None;
                    };
                    let method = String::from_utf16(method).ok()?;
                    if rule.descriptor != HTTP_METHOD
                        || hyper::Method::from_bytes(method.as_bytes()).is_err()
                        || policy.methods.iter().any(|(name, _)| name == &method)
                    {
                        return None;
                    }
                    policy
                        .methods
                        .push((method, access(rule, "emptyRoleSemantic", basic)?));
                }
            }
            _ => return None,
        }
    }
    Some(policy)
}

fn access(rule: &RuntimeAnnotation, semantic_key: &str, basic: bool) -> Option<ServletAccess> {
    let mut deny = false;
    let mut allowed = Vec::new();
    for (key, value) in &rule.elements {
        match (key.as_str(), value) {
            ("value", AnnotationValue::String(_)) if rule.descriptor == HTTP_METHOD => {}
            (key, AnnotationValue::Enum { descriptor, name })
                if key == semantic_key && descriptor == SEMANTIC =>
            {
                deny = match name.as_str() {
                    "PERMIT" => false,
                    "DENY" => true,
                    _ => return None,
                };
            }
            ("transportGuarantee", AnnotationValue::Enum { descriptor, name })
                if descriptor == GUARANTEE && name == "NONE" => {}
            ("rolesAllowed", AnnotationValue::Array(roles)) => {
                for role in roles {
                    let AnnotationValue::String(role) = role else {
                        return None;
                    };
                    let role = String::from_utf16(role).ok()?;
                    if role.is_empty() || role.contains('\0') {
                        return None;
                    }
                    allowed.push(role);
                }
            }
            _ => return None,
        }
    }
    if allowed.is_empty() {
        Some(ServletAccess::Denied(deny))
    } else if basic && !deny {
        Some(ServletAccess::Roles(allowed))
    } else {
        None
    }
}

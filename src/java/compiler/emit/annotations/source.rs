use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};

use crate::java::{
    classfile::RuntimeAnnotation,
    compiler::{
        JavaVersion,
        enter::{Declarations, TypeId, TypeOrigin},
        resolve::{Class, ResolvedType, Resolver},
        signature::Type,
        syntax::{
            Modifier, TypeDeclarationKind,
            members::{MemberKind, MethodResult},
        },
    },
};

use super::{Binder, Element, Scope, repeatable::REPEATABLE};
use crate::java::compiler::emit::source_error;

#[derive(Default)]
pub(in crate::java::compiler::emit) struct SourceAnnotations<'tree> {
    types: HashMap<TypeId, SourceAnnotation<'tree>>,
}

pub(super) struct SourceAnnotation<'tree> {
    pub(super) elements: Vec<Element<'tree>>,
    pub(super) meta: Vec<RuntimeAnnotation>,
}

impl<'tree> SourceAnnotations<'tree> {
    pub(in crate::java::compiler::emit) fn collect(
        declarations: &Declarations<'tree>,
        resolver: &Resolver<'_, 'tree>,
        release: JavaVersion,
    ) -> Result<Self> {
        let mut result = Self::default();
        let mut edges = HashMap::new();
        for owner in declarations.type_ids() {
            let declaration = declarations.ty(owner);
            let TypeOrigin::Explicit(tree) = declaration.origin else {
                continue;
            };
            if !matches!(tree.kind, TypeDeclarationKind::AnnotationInterface) {
                continue;
            }
            let body = tree
                .body
                .members
                .as_ref()
                .context("missing annotation interface body")?;
            let mut elements = Vec::new();
            let mut names = HashSet::new();
            let mut references = Vec::new();
            for member in &body.declarations {
                let MemberKind::Method(method) = &member.kind else {
                    continue;
                };
                let name = method.name.text.as_str();
                let checked = (|| {
                    ensure!(names.insert(name), "duplicate annotation element {name}");
                    ensure!(
                        !matches!(name, "annotationType" | "clone" | "finalize" | "getClass" | "hashCode" | "notify" | "notifyAll" | "toString" | "wait"),
                        "annotation element {name} conflicts with a method of Object or Annotation"
                    );
                    let MethodResult::Type(ty) = &method.result else { bail!("annotation elements require a result type") };
                    let element_type = resolver.scoped_source_type(declaration.source, owner, ty, method.dimensions.len(), &[], true)?;
                    let scalar = match &element_type { Type::Array(inner) => inner.as_ref(), _ => &element_type };
                    if !matches!(scalar, Type::Primitive('Z' | 'B' | 'S' | 'C' | 'I' | 'J' | 'F' | 'D'))
                        && !matches!(scalar, Type::Class { name, .. } if name == "java/lang/String" || name == "java/lang/Class")
                    {
                        let Ok(ResolvedType::Class(class)) = resolver.resolve_type_base(declaration.source, Some(owner), ty) else {
                            bail!("invalid annotation element type {}", element_type.signature());
                        };
                        let annotation_interface = match class {
                            Class::Source(id) => {
                                let annotation = matches!(declarations.ty(id).origin, TypeOrigin::Explicit(tree) if matches!(tree.kind, TypeDeclarationKind::AnnotationInterface));
                                if annotation {
                                    references.push(id);
                                }
                                annotation
                            }
                            Class::Binary(id) => resolver.binary_type(id).annotation.is_some(),
                        };
                        ensure!(matches!(scalar, Type::Class { .. }) && (annotation_interface || resolver.is_enum_class(class)),
                            "invalid annotation element type {}", element_type.signature());
                    }
                    Ok(Element { name, ty: element_type, has_default: method.default.is_some() })
                })().map_err(|error| source_error(declaration.source, Some(method.name.span), format!("{}: {error:#}", declaration.binary_name)))?;
                elements.push(checked);
            }
            result.types.insert(
                owner,
                SourceAnnotation {
                    elements,
                    meta: Vec::new(),
                },
            );
            edges.insert(owner, references);
        }
        check_cycles(declarations, &edges)?;
        // Element types are available for every input before deriving retention
        // and targets. An annotation may itself be marked with that annotation.
        for owner in declarations
            .type_ids()
            .filter(|owner| edges.contains_key(owner))
        {
            let declaration = declarations.ty(owner);
            let TypeOrigin::Explicit(tree) = declaration.origin else {
                unreachable!()
            };
            let binder = Binder {
                resolver,
                source_annotations: &result,
                source: declaration.source,
                release,
                local_constant: None,
            };
            let scope = Scope {
                owner: declaration.enclosing_type,
                static_context: false,
                field_declaration: false,
            };
            let mut meta = Vec::new();
            for modifier in &tree.modifiers {
                if let Modifier::Annotation(annotation) = modifier
                    && let Ok(class) = binder.class(annotation, scope)
                    && matches!(
                        resolver.binary_name(class),
                        "java.lang.annotation.Retention"
                            | "java.lang.annotation.Target"
                            | "java.lang.annotation.Repeatable"
                            | "java.lang.annotation.Inherited"
                            | "java.lang.annotation.Documented"
                    )
                {
                    let marker =
                        binder
                            .bind_resolved(annotation, class, scope)
                            .map_err(|error| {
                                source_error(
                                    declaration.source,
                                    Some(annotation.span),
                                    format!("{}: {error:#}", declaration.binary_name),
                                )
                            })?;
                    meta.push(marker);
                }
            }
            result.types.get_mut(&owner).unwrap().meta = meta;
        }
        for owner in declarations.type_ids() {
            let Some(annotation) = result.get(owner) else {
                continue;
            };
            if !annotation
                .meta
                .iter()
                .any(|marker| marker.descriptor == REPEATABLE)
            {
                continue;
            }
            let declaration = declarations.ty(owner);
            let binder = Binder {
                resolver,
                source_annotations: &result,
                source: declaration.source,
                release,
                local_constant: None,
            };
            let base = Class::Source(owner);
            let checked = || {
                let container = binder
                    .repeatable_container(base)?
                    .context("cannot resolve @Repeatable annotation container")?;
                binder.validate_container(base, container)
            };
            checked().map_err(|error| {
                source_error(
                    declaration.source,
                    Some(declaration.span),
                    format!("{}: {error:#}", declaration.binary_name),
                )
            })?;
        }
        Ok(result)
    }

    pub(super) fn get(&self, owner: TypeId) -> Option<&SourceAnnotation<'tree>> {
        self.types.get(&owner)
    }
}

fn check_cycles(
    declarations: &Declarations<'_>,
    edges: &HashMap<TypeId, Vec<TypeId>>,
) -> Result<()> {
    let mut active = HashSet::new();
    let mut finished = HashSet::new();
    for root in declarations
        .type_ids()
        .filter(|owner| edges.contains_key(owner))
    {
        let mut pending = vec![(root, false)];
        while let Some((owner, leaving)) = pending.pop() {
            if leaving {
                active.remove(&owner);
                finished.insert(owner);
            } else if !finished.contains(&owner) {
                if !active.insert(owner) {
                    let declaration = declarations.ty(owner);
                    return Err(source_error(
                        declaration.source,
                        Some(declaration.span),
                        format!("cyclic annotation element type {}", declaration.binary_name),
                    ));
                }
                pending.push((owner, true));
                pending.extend(edges[&owner].iter().copied().map(|target| (target, false)));
            }
        }
    }
    Ok(())
}

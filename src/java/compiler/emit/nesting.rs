//! Classfile attributes for nested source types and their referenced members.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};

use crate::java::classfile::EnclosingMethod;
use crate::java::compiler::enter::Declarations;

use super::{Class, ClassEmitter, TypeId, classfile::InnerClass, syntax::members::MemberKind};

#[derive(Default)]
pub(super) struct Nests {
    hosts: HashMap<TypeId, String>,
    members: HashMap<TypeId, Vec<String>>,
}

impl Nests {
    pub(super) fn new(declarations: &Declarations<'_>) -> Self {
        let mut nests = Self::default();
        let mut roots = HashMap::new();
        // Declaration entry visits each enclosing type before its members.
        for id in declarations.type_ids() {
            let declaration = declarations.ty(id);
            if let Some(owner) = declaration.enclosing_type {
                let root = roots.get(&owner).copied().unwrap_or(owner);
                roots.insert(id, root);
                nests
                    .hosts
                    .insert(id, declarations.ty(root).binary_name.replace('.', "/"));
                nests
                    .members
                    .entry(root)
                    .or_default()
                    .push(declaration.binary_name.replace('.', "/"));
            }
        }
        nests
    }

    pub(super) fn attributes(&self, owner: TypeId) -> (Option<&str>, &[String]) {
        (
            self.hosts.get(&owner).map(String::as_str),
            self.members.get(&owner).map_or(&[], Vec::as_slice),
        )
    }
}

impl ClassEmitter<'_, '_> {
    pub(super) fn enclosing_method(&self) -> Result<Option<EnclosingMethod>> {
        let declaration = self.resolver.source_declaration(self.owner);
        let Some(local) = &declaration.local else {
            return Ok(None);
        };
        let owner = declaration
            .enclosing_type
            .context("local type has no enclosing class")?;
        let method = match local.enclosing_member.map(|member| &member.kind) {
            Some(MemberKind::Method(method)) => Some((
                method.name.text.clone(),
                self.resolver
                    .source_method_descriptor(owner, method)
                    .map_err(|error| {
                        anyhow::anyhow!("invalid enclosing method descriptor: {error:?}")
                    })?,
            )),
            Some(MemberKind::Constructor(constructor)) => Some((
                "<init>".into(),
                self.captures.descriptor(
                    Class::Source(owner),
                    &self
                        .resolver
                        .source_constructor_descriptor(owner, constructor.name.span.start)
                        .map_err(|error| {
                            anyhow::anyhow!("invalid enclosing constructor descriptor: {error:?}")
                        })?
                        .context("missing enclosing constructor descriptor")?,
                ),
            )),
            _ => None,
        };
        Ok(Some(EnclosingMethod {
            class: self.internal_name(Class::Source(owner)),
            method,
        }))
    }

    pub(super) fn inner_classes<'a>(
        &self,
        members: &[super::syntax::members::Member],
        references: impl Iterator<Item = &'a str>,
    ) -> Vec<InnerClass> {
        let current = Class::Source(self.owner);
        let nested = members.iter().filter_map(|member| {
            let MemberKind::NestedType(ty) = &member.kind else {
                return None;
            };
            self.resolver.member(current, &ty.name.text)
        });
        let referenced = references.filter_map(|name| {
            let name = name.trim_start_matches('[');
            let name = name
                .strip_prefix('L')
                .and_then(|name| name.strip_suffix(';'))
                .unwrap_or(name);
            self.resolver.class_from_descriptor(self.source, name)
        });
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        for class in std::iter::once(current)
            .chain(nested)
            .chain(self.resolver.local_types(self.owner).map(Class::Source))
            .chain(referenced)
        {
            let mut member = class;
            while let Some(owner) = self.resolver.enclosing(member) {
                if !seen.insert(member) {
                    break;
                }
                let class = self.internal_name(member);
                let owner_name = self.internal_name(owner);
                let local_name = match member {
                    Class::Source(id) => {
                        let declaration = self.resolver.source_declaration(id);
                        declaration
                            .local
                            .as_ref()
                            .map(|_| declaration.simple_name.as_str())
                    }
                    Class::Binary(_) => None,
                };
                let (enclosing, simple_name) = if let Some(name) = local_name {
                    (None, name.to_owned())
                } else {
                    let name = class
                        .strip_prefix(&owner_name)
                        .and_then(|name| name.strip_prefix('$'))
                        .expect("member type binary name follows its enclosing type")
                        .to_owned();
                    (Some(owner_name), name)
                };
                entries.push(InnerClass {
                    owner: enclosing,
                    simple_name: (!simple_name.is_empty()).then_some(simple_name),
                    class,
                    access: self.resolver.inner_class_access(member),
                });
                member = owner;
            }
        }
        entries
    }
}

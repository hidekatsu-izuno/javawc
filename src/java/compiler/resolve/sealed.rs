use std::collections::HashSet;

use crate::java::classfile::{ABSTRACT, FINAL};

use super::{
    Class, HierarchyDiagnostic, HierarchyError, Modifier, ResolvedType, Resolver, TypeId,
    TypeOrigin, named_module, syntax::TypeDeclarationKind,
};

impl Resolver<'_, '_> {
    pub(in crate::java::compiler) fn is_abstract_type(&self, class: Class) -> bool {
        self.is_interface_class(class) || self.access(class) & ABSTRACT != 0
    }
    pub(in crate::java::compiler) fn source_permitted_subclasses(
        &self,
        id: TypeId,
    ) -> Result<Option<Vec<Class>>, HierarchyError> {
        let declaration = self.declarations.ty(id);
        if self.declarations.release().release() >= 17 && declaration.enum_has_constant_classes() {
            return Ok(Some(
                self.local_types(id)
                    .filter(|&child| self.declarations.ty(child).is_enum_constant_class())
                    .map(Class::Source)
                    .collect(),
            ));
        }
        let TypeOrigin::Explicit(tree) = declaration.origin else {
            return Ok(None);
        };
        if !tree
            .modifiers
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Sealed(_)))
        {
            return if tree.permits.is_empty() {
                Ok(None)
            } else {
                Err(HierarchyError::InvalidSealingModifiers)
            };
        }
        let parent = Class::Source(id);
        let mut children = Vec::new();
        if tree.permits.is_empty() {
            children.extend(
                self.declarations
                    .type_ids()
                    .filter(|&child| {
                        child != id && self.declarations.ty(child).source == declaration.source
                    })
                    .map(Class::Source)
                    .filter(|&child| self.direct_supertypes(child).contains(&parent)),
            );
        } else {
            for name in &tree.permits {
                let path: Vec<_> = name.iter().map(|segment| segment.text.as_str()).collect();
                match self.resolve(declaration.source, Some(id), &path) {
                    Ok(ResolvedType::Class(child)) => children.push(child),
                    Ok(_) => return Err(HierarchyError::ExpectedClass),
                    Err(error) => return Err(HierarchyError::Unresolved(error)),
                }
            }
        }
        if children.is_empty() {
            return Err(HierarchyError::MissingPermittedSubclasses);
        }
        let mut seen = HashSet::new();
        for &child in &children {
            if !seen.insert(child) {
                return Err(HierarchyError::DuplicatePermittedSubtype(child));
            }
            if !self.same_sealing_domain(parent, child)
                || !self.direct_supertypes(child).contains(&parent)
            {
                return Err(HierarchyError::InvalidPermittedSubtype(child));
            }
        }
        Ok(Some(children))
    }

    /// A missing child in a binary permits list still denotes a possible
    /// subtype, so it cannot be dropped during exhaustiveness checking.
    pub(in crate::java::compiler) fn permitted_classes(
        &self,
        class: Class,
    ) -> Result<Option<Vec<Option<Class>>>, HierarchyError> {
        match class {
            Class::Source(id) => Ok(self
                .source_permitted_subclasses(id)?
                .map(|children| children.into_iter().map(Some).collect())),
            Class::Binary(id) => {
                let parent = self.classpath.ty(id);
                Ok(parent.permitted_subclasses.as_ref().map(|names| {
                    names
                        .iter()
                        .map(|name| {
                            self.declarations
                                .binary_type(named_module(&parent.module), name)
                                .map(Class::Source)
                                .or_else(|| {
                                    self.classpath
                                        .binary_type(&parent.module, name)
                                        .map(Class::Binary)
                                })
                        })
                        .collect()
                }))
            }
        }
    }

    pub(super) fn sealing_issues(&self, id: TypeId) -> Vec<HierarchyDiagnostic> {
        let class = Class::Source(id);
        let declaration = self.declarations.ty(id);
        let TypeOrigin::Explicit(tree) = declaration.origin else {
            return Vec::new();
        };
        let diagnostic = |kind| HierarchyDiagnostic {
            class: id,
            span: tree.keyword_span,
            kind,
        };
        let sealed = tree
            .modifiers
            .iter()
            .filter(|modifier| matches!(modifier, Modifier::Sealed(_)))
            .count();
        let non_sealed = tree
            .modifiers
            .iter()
            .filter(|modifier| matches!(modifier, Modifier::NonSealed(_)))
            .count();
        let final_class = self.access(class) & FINAL != 0;
        let mut issues = Vec::new();
        if sealed + non_sealed + usize::from(final_class) > 1
            || ((sealed != 0 || non_sealed != 0)
                && !matches!(
                    tree.kind,
                    TypeDeclarationKind::Class { .. } | TypeDeclarationKind::Interface { .. }
                ))
        {
            issues.push(diagnostic(HierarchyError::InvalidSealingModifiers));
        }
        if let Err(error) = self.source_permitted_subclasses(id) {
            issues.push(diagnostic(error));
        }

        let mut sealed_parent = false;
        for parent in self.direct_supertypes(class) {
            let permitted = match parent {
                Class::Source(parent) => self
                    .source_permitted_subclasses(parent)
                    .ok()
                    .flatten()
                    .map(|children| children.contains(&class)),
                Class::Binary(parent) => self
                    .classpath
                    .ty(parent)
                    .permitted_subclasses
                    .as_ref()
                    .map(|children| children.iter().any(|name| name == self.binary_name(class))),
            };
            if let Some(permitted) = permitted {
                sealed_parent = true;
                if !permitted || !self.same_sealing_domain(parent, class) {
                    issues.push(diagnostic(HierarchyError::UnpermittedSubtype(parent)));
                }
            }
        }
        if sealed_parent && !final_class && sealed == 0 && non_sealed == 0 {
            issues.push(diagnostic(HierarchyError::RequiresSealingModifier));
        }
        if !sealed_parent && non_sealed != 0 {
            issues.push(diagnostic(HierarchyError::UnsealedParentRequired));
        }
        issues
    }

    fn same_sealing_domain(&self, parent: Class, child: Class) -> bool {
        let module = self.module(parent);
        module == self.module(child)
            && (!module.is_empty() || self.package(parent) == self.package(child))
    }
}

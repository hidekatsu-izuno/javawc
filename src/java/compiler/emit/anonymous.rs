//! Constructor bindings and initializer effects of anonymous source classes.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use crate::java::compiler::{
    enter::TypeId,
    resolve::{Class, ConstructorBinding, InvocationTypeArgument, method_signature},
};

use anyhow::{Context, Result};

use super::{
    ClassEmitter, Member, TypeScope,
    body::{BodyEmitter, Initializer},
    classfile::Pool,
};

#[derive(Clone, Default)]
pub(super) struct AnonymousClasses {
    constructors: RefCell<HashMap<TypeId, (ConstructorBinding, bool)>>,
    exceptions: RefCell<HashMap<TypeId, Vec<InvocationTypeArgument>>>,
    changed: Cell<bool>,
    pub(super) discovering: bool,
}

impl ClassEmitter<'_, '_> {
    pub(super) fn anonymous_descriptor(&self, class: TypeId, forwarded: &str) -> String {
        let class = Class::Source(class);
        let descriptor = if let Some(outer) = self.resolver.constructor_outer(class) {
            format!("(L{};{}", self.internal_name(outer), &forwarded[1..])
        } else {
            forwarded.to_owned()
        };
        self.captures.descriptor(class, &descriptor)
    }

    pub(super) fn anonymous_constructor(
        &self,
        pool: &mut Pool,
        initializers: &[Initializer<'_>],
    ) -> Result<Member> {
        let binding = self
            .anonymous
            .constructor(self.owner)
            .context("missing constructor binding for anonymous class")?;
        let (parameters, _) = method_signature(&binding.descriptor)
            .context("invalid superclass constructor descriptor")?;
        let mut emitter = BodyEmitter::new(self, pool, TypeScope::default(), &[], &[], "V")?;
        emitter.add_anonymous_parameters(&parameters)?;
        emitter.anonymous_super(&binding, &parameters, initializers)?;
        let exceptions = emitter.escaping_exceptions();
        self.anonymous
            .update_exceptions(self.owner, exceptions.clone());
        emitter.set_declared_exceptions(&exceptions);
        let body = emitter.finish()?;
        let mut metadata = Vec::new();
        if self.outer_field().is_some() {
            metadata.push((
                None,
                crate::java::classfile::FINAL | crate::java::classfile::MANDATED,
            ));
        }
        metadata.extend(parameters.iter().map(|_| (None, 0)));
        metadata.extend(self.capture_parameters());
        let descriptor = self.anonymous_descriptor(self.owner, &binding.descriptor);
        Ok(Member {
            annotations: Default::default(),
            exceptions: Self::erased_exceptions(&exceptions),
            signature: (descriptor != binding.descriptor).then_some(binding.descriptor),
            access: 0,
            name: "<init>".into(),
            descriptor,
            body: Some(body),
            parameters: metadata,
        })
    }
}

impl AnonymousClasses {
    pub fn save_constructor(&self, owner: TypeId, binding: &ConstructorBinding, diamond: bool) {
        self.constructors
            .borrow_mut()
            .insert(owner, (binding.clone(), diamond));
    }

    pub fn constructor(&self, owner: TypeId) -> Option<ConstructorBinding> {
        self.constructors
            .borrow()
            .get(&owner)
            .map(|(binding, _)| binding.clone())
    }

    pub fn uses_diamond(&self, owner: TypeId) -> bool {
        self.constructors
            .borrow()
            .get(&owner)
            .is_some_and(|(_, diamond)| *diamond)
    }

    pub fn exceptions(&self, owner: TypeId) -> Vec<InvocationTypeArgument> {
        self.exceptions
            .borrow()
            .get(&owner)
            .cloned()
            .unwrap_or_default()
    }

    pub fn update_exceptions(&self, owner: TypeId, exceptions: Vec<InvocationTypeArgument>) {
        let mut all = self.exceptions.borrow_mut();
        let entry = all.entry(owner).or_default();
        if *entry != exceptions {
            *entry = exceptions;
            self.changed.set(true);
        }
    }

    pub fn advance(&self) -> bool {
        self.changed.replace(false)
    }
}

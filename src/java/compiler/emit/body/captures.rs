//! Captured locals and synthetic constructor parameters for local classes.

use std::{cell::RefCell, collections::HashMap};

use anyhow::{Context, Result, ensure};

use crate::java::{
    classfile::{FINAL, SYNTHETIC},
    compiler::{enter::TypeId, resolve::Class, syntax::TypeDeclaration},
};

use super::super::{ClassEmitter, Member};
use super::{BodyEmitter, Code, GenericType, Local, LocalUse, Value, slots, type_offset};

pub(super) const PARAMETER_PREFIX: &str = "#capture";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct VariableId {
    pub source: usize,
    pub position: usize,
}

#[derive(Clone)]
struct Capture {
    variable: VariableId,
    name: String,
    descriptor: String,
    generic_type: Option<GenericType>,
}

impl Capture {
    fn parameter(&self) -> String {
        format!("{PARAMETER_PREFIX}{}", self.variable.position)
    }
}

#[derive(Clone, Default)]
pub(in crate::java::compiler::emit) struct Captures {
    layout: HashMap<TypeId, Vec<Capture>>,
    scopes: RefCell<HashMap<TypeId, HashMap<String, Local>>>,
    discovered: RefCell<HashMap<TypeId, Vec<Capture>>>,
}

impl Captures {
    pub fn advance(&mut self) -> bool {
        let mut changed = false;
        for (owner, captures) in self.discovered.get_mut().drain() {
            let layout = self.layout.entry(owner).or_default();
            for capture in captures {
                if !layout
                    .iter()
                    .any(|entry| entry.variable == capture.variable)
                {
                    layout.push(capture);
                    changed = true;
                }
            }
        }
        self.scopes.get_mut().clear();
        changed
    }

    fn layout(&self, owner: TypeId) -> &[Capture] {
        self.layout.get(&owner).map_or(&[], Vec::as_slice)
    }

    pub fn descriptor(&self, class: Class, descriptor: &str) -> String {
        let Class::Source(owner) = class else {
            return descriptor.to_owned();
        };
        let captures = self.layout(owner);
        if captures.is_empty() {
            return descriptor.to_owned();
        }
        let mut descriptor = descriptor[..descriptor.len() - 2].to_owned();
        for capture in captures {
            descriptor.push_str(&capture.descriptor);
        }
        descriptor.push_str(")V");
        descriptor
    }

    fn discover(&self, owner: TypeId, capture: &Capture) {
        if self
            .layout(owner)
            .iter()
            .any(|entry| entry.variable == capture.variable)
        {
            return;
        }
        let mut discovered = self.discovered.borrow_mut();
        let captures = discovered.entry(owner).or_default();
        if !captures
            .iter()
            .any(|entry| entry.variable == capture.variable)
        {
            captures.push(capture.clone());
        }
    }
}

impl ClassEmitter<'_, '_> {
    fn capture_field_name(&self, owner: TypeId, capture: &Capture) -> String {
        let name = format!("val${}", capture.name);
        let another_capture = self
            .captures
            .layout(owner)
            .iter()
            .find(|entry| entry.name == capture.name)
            .is_some_and(|first| first.variable != capture.variable);
        if another_capture || self.resolver.declares_field(Class::Source(owner), &name) {
            // A hyphen makes the name distinct from Java source declarations.
            format!("val-javawc${}", capture.variable.position)
        } else {
            name
        }
    }

    pub(in crate::java::compiler::emit) fn capture_fields(&self) -> impl Iterator<Item = Member> {
        self.captures
            .layout(self.owner)
            .iter()
            .map(|capture| Member {
                annotations: Default::default(),
                exceptions: Vec::new(),
                signature: None,
                access: FINAL | SYNTHETIC,
                name: self.capture_field_name(self.owner, capture),
                descriptor: capture.descriptor.clone(),
                body: None,
                parameters: Vec::new(),
            })
    }

    pub(in crate::java::compiler::emit) fn capture_parameters(
        &self,
    ) -> impl Iterator<Item = (Option<String>, u16)> {
        self.captures.layout(self.owner).iter().map(|capture| {
            (
                Some(self.capture_field_name(self.owner, capture)),
                FINAL | SYNTHETIC,
            )
        })
    }
}

impl BodyEmitter<'_, '_, '_> {
    pub(super) fn enter_capture_scope(&mut self, declaration: &TypeDeclaration) -> Result<()> {
        let owner = self
            .class
            .resolver
            .local_types(self.class.owner)
            .find(|&id| self.class.resolver.source_declaration(id).span == declaration.keyword_span)
            .context("missing local class declaration")?;
        self.remember_capture_scope(owner)
    }

    pub(super) fn remember_capture_scope(&mut self, owner: TypeId) -> Result<()> {
        let mut locals = self
            .lambda_scope
            .as_ref()
            .map_or_else(HashMap::new, |scope| scope.enclosing_locals.clone());
        locals.extend(
            self.locals
                .iter()
                .filter(|(_, local)| local.variable.is_some())
                .map(|(name, local)| (name.clone(), local.clone())),
        );
        for capture in self.class.captures.layout(owner) {
            if let Some(local) = locals
                .get(&capture.name)
                .filter(|local| local.variable == Some(capture.variable))
            {
                validate_capture(local, &capture.name)?;
                if !self.analyzing_lambda {
                    local.usage.set(LocalUse::Captured);
                }
            }
        }
        self.class
            .captures
            .scopes
            .borrow_mut()
            .insert(owner, locals);
        Ok(())
    }

    fn captured_local(&self, name: &str, variable: Option<VariableId>) -> Option<(TypeId, Local)> {
        let resolver = self.class.resolver;
        let scopes = self.class.captures.scopes.borrow();
        if scopes.is_empty() {
            return None;
        }
        let classes = std::iter::successors(Some(Class::Source(self.class.owner)), |&class| {
            resolver.enclosing(class)
        });
        let (owner, local) = classes.clone().find_map(|class| {
            let Class::Source(owner) = class else {
                return None;
            };
            let local = scopes.get(&owner)?.get(name)?;
            variable
                .is_none_or(|variable| local.variable == Some(variable))
                .then_some((owner, local))
        })?;
        if variable.is_none() {
            for class in classes {
                if resolver.field_in_scope(self.class.owner, class, name) {
                    return None;
                }
                if class == Class::Source(owner) {
                    break;
                }
            }
        }
        Some((owner, local.clone()))
    }

    pub(super) fn capture_constant(&self, name: &str) -> Option<Option<super::control::Constant>> {
        self.captured_local(name, None).map(|(owner, local)| {
            if self.capture_instance_available(owner) && local.assignment.definitely_assigned() {
                local.constant
            } else {
                None
            }
        })
    }

    pub(super) fn named_capture(&mut self, name: &str) -> Result<Option<Value>> {
        self.captured_local(name, None)
            .map(|(owner, local)| self.load_capture(owner, name, &local))
            .transpose()
    }

    fn load_capture(&mut self, owner: TypeId, name: &str, local: &Local) -> Result<Value> {
        ensure!(
            self.capture_instance_available(owner),
            "captured variable {name} is unavailable in a static context"
        );
        validate_capture(local, name)?;
        if let Some(constant) = &local.constant {
            return self.load_constant(constant);
        }
        let capture = Capture {
            variable: local.variable.context("missing captured local identity")?,
            name: name.into(),
            descriptor: local.descriptor.clone(),
            generic_type: local.generic_type.clone(),
        };
        let code = if self.in_early_construction() && owner == self.class.owner {
            match self.locals.get(&capture.parameter()) {
                Some(parameter) => {
                    if let Some(scope) = &mut self.lambda_scope {
                        scope.captures.insert(capture.parameter());
                    }
                    load_local(parameter)?
                }
                // During capture discovery, constructor slots are assigned on the next pass.
                None => zero(&capture.descriptor)?,
            }
        } else {
            let mut code = self.lexical_this(owner)?.code;
            let field = self.pool.member(
                9,
                &self.class.internal_name(Class::Source(owner)),
                &self.class.capture_field_name(owner, &capture),
                &capture.descriptor,
            )?;
            code.indexed(0xb4, field, 1, slots(&capture.descriptor))?;
            code
        };
        self.class.captures.discover(owner, &capture);
        Ok(Value {
            descriptor: capture.descriptor,
            generic_type: capture.generic_type,
            code,
        })
    }

    fn capture_instance_available(&self, owner: TypeId) -> bool {
        !self.static_context
            && std::iter::successors(Some(Class::Source(self.class.owner)), |&class| {
                self.class.resolver.constructor_outer(class)
            })
            .any(|class| class == Class::Source(owner))
    }

    pub(super) fn capture_arguments(&mut self, class: Class) -> Result<Vec<Value>> {
        let Class::Source(owner) = class else {
            return Ok(Vec::new());
        };
        self.class
            .captures
            .layout(owner)
            .iter()
            .map(|capture| {
                let name = &capture.name;
                if let Some(local) = self
                    .locals
                    .get(name)
                    .filter(|local| local.variable == Some(capture.variable))
                {
                    validate_capture(local, name)?;
                    if let Some(scope) = &mut self.lambda_scope
                        && scope.enclosing_names.contains(name)
                    {
                        scope.captures.insert(name.clone());
                    }
                    return Ok(Value {
                        code: load_local(local)?,
                        descriptor: capture.descriptor.clone(),
                        generic_type: capture.generic_type.clone(),
                    });
                }
                let (owner, local) = self
                    .captured_local(name, Some(capture.variable))
                    .with_context(|| format!("captured local {name} is unavailable"))?;
                self.load_capture(owner, name, &local)
            })
            .collect()
    }

    pub(in crate::java::compiler::emit) fn add_capture_parameters(&mut self) -> Result<()> {
        for capture in self.class.captures.layout(self.class.owner) {
            self.add_local(&capture.parameter(), capture.descriptor.clone(), true)?;
            ensure!(
                self.next_slot <= 255,
                "constructor parameters exceed 255 slots"
            );
        }
        Ok(())
    }

    pub(super) fn store_captures(&mut self) -> Result<()> {
        for capture in self.class.captures.layout(self.class.owner) {
            let parameter = &self.locals[&capture.parameter()];
            let field = self.pool.member(
                9,
                &self.class.name,
                &self.class.capture_field_name(self.class.owner, capture),
                &capture.descriptor,
            )?;
            self.code.op(&[0x2a], 0, 1)?;
            self.code.append(load_local(parameter)?)?;
            self.code
                .indexed(0xb5, field, slots(&capture.descriptor) + 1, 0)?;
        }
        Ok(())
    }
}

fn validate_capture(local: &Local, name: &str) -> Result<()> {
    ensure!(
        local.assignment.definitely_assigned(),
        "captured variable {name} may not have been initialized"
    );
    ensure!(
        local.usage.get() != LocalUse::Written,
        "captured variable {name} must be final or effectively final"
    );
    Ok(())
}

fn load_local(local: &Local) -> Result<Code> {
    let mut code = Code::default();
    code.local(
        0x15 + type_offset(&local.descriptor),
        local.slot,
        0,
        slots(&local.descriptor),
    )?;
    Ok(code)
}

fn zero(descriptor: &str) -> Result<Code> {
    let mut code = Code::default();
    let opcode = match descriptor.as_bytes()[0] {
        b'L' | b'[' => 0x01,
        b'J' => 0x09,
        b'F' => 0x0b,
        b'D' => 0x0e,
        _ => 0x03,
    };
    code.op(&[opcode], 0, slots(descriptor))?;
    Ok(code)
}

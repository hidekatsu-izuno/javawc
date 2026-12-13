//! A class resolves all declarations in the requested visibility and member
//! category together, even if a constant name narrowed the linked members.
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek},
};
use wasm_encoder::{BlockType, Instruction as W};

use super::super::{
    concat::word,
    exceptions, field_type,
    link::Linker,
    signature_resolution::{MethodSearch, SignatureFailure, signature_failure, type_failure},
};
use super::{Classes, Kind, PUBLIC, Registry, declared_ids, records::MissingType};
use crate::java::classfile::STATIC;

enum Failure {
    Descriptor(MissingType),
    Constant(Vec<W<'static>>),
}

#[derive(Default)]
pub(super) struct Failures {
    entries: BTreeMap<(u32, Kind, bool), u32>,
    names: BTreeMap<String, u32>,
    errors: Vec<Failure>,
}

impl Failures {
    pub fn scan<R: Read + Seek>(
        &mut self,
        owner: u32,
        kind: Kind,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        let Some(file) = linker.classes.file(owner) else {
            return Ok(());
        };
        if kind == Kind::Field {
            for field in &file.fields {
                let mut error = None;
                field_type(&field.descriptor, |name| {
                    error = type_failure(&mut linker.classes, name);
                    Ok(0)
                })?;
                if let Some(mut failure) = error {
                    // The Java 8 and 11 reflection paths report a reference
                    // field's descriptor, including the leading L and trailing ;.
                    if failure.definitions.direct.is_none()
                        && linker.classes.target_release() <= 11
                        && field
                            .descriptor
                            .strip_prefix('L')
                            .and_then(|d| d.strip_suffix(';'))
                            == Some(failure.detail.as_str())
                    {
                        failure.detail = field.descriptor.clone();
                    }
                    self.register(owner, kind, field.access, failure, linker)?;
                    if field.access & PUBLIC != 0 {
                        break;
                    }
                }
            }
        } else {
            for method in &file.methods {
                if method.name == "<clinit>"
                    || (method.name == "<init>") != (kind == Kind::Constructor)
                {
                    continue;
                }
                if let Some(failure) = signature_failure(&mut linker.classes, method)? {
                    self.register(owner, kind, method.access, failure, linker)?;
                    if method.access & PUBLIC != 0 {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn register<R: Read + Seek>(
        &mut self,
        owner: u32,
        kind: Kind,
        access: u16,
        failure: SignatureFailure,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        let marker = if let Some(index) = failure.exception_index
            && (linker.classes.archive_key(owner).is_some()
                || linker.classes.defined_identity(owner).is_some())
        {
            // Exceptions attributes are symbolic references. Share the same
            // failure cache as ldc, scoped to the class and constant-pool slot.
            let mut code = Vec::new();
            linker.emit_class_constant(owner, index, &mut code)?;
            code.push(W::Unreachable);
            let id = self.errors.len() as u32;
            self.errors.push(Failure::Constant(code));
            !id
        } else if let Some(error) = failure.definitions.direct {
            let mut code = Vec::new();
            exceptions::throw_new_with_message(
                linker.exception(error.builtin()),
                W::Call(word(&failure.detail, linker)),
                &mut code,
            );
            let id = self.errors.len() as u32;
            self.errors.push(Failure::Constant(code));
            !id
        } else {
            *self.names.entry(failure.detail).or_insert_with_key(|name| {
                let id = self.errors.len() as u32;
                self.errors
                    .push(Failure::Descriptor(MissingType::new(name, linker)));
                !id
            })
        };
        self.entries.entry((owner, kind, false)).or_insert(marker);
        if access & PUBLIC != 0 {
            self.entries.entry((owner, kind, true)).or_insert(marker);
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn emit(&self, value: u32, cause: u32, code: &mut Vec<W<'static>>) {
        if self.is_empty() {
            return;
        }
        code.extend([
            W::LocalGet(value),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        for (id, error) in self.errors.iter().enumerate() {
            code.extend([
                W::LocalGet(value),
                W::I32Const(!(id as i32)),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            match error {
                Failure::Descriptor(error) => error.emit(cause, code),
                Failure::Constant(ops) => code.extend_from_slice(ops),
            }
            code.push(W::End);
        }
        code.extend([W::Unreachable, W::End]);
    }

    // Class.getMethod stops only the path containing a matching declaration.
    // Other interfaces can still fail, even if a superclass supplied a method.
    // Java 8 returns a superclass result before consulting subclass interfaces.
    pub fn method_failure<R: Read + Seek>(
        &self,
        owner: u32,
        candidate: u32,
        registry: &Registry,
        classes: &Classes<R>,
    ) -> Option<u32> {
        let wanted = &registry.members[candidate as usize];
        let mut search = MethodSearch::new(owner);
        while let Some((current, interface_base)) = search.next() {
            if let Some(&marker) = self.entries.get(&(current, Kind::Method, true)) {
                return Some(marker);
            }
            let interface = classes.is_interface(current);
            let matched = declared_ids(&registry.by_owner, current, Kind::Method).any(|id| {
                let method = &registry.members[id as usize];
                method.access & PUBLIC != 0
                    && (current == owner || !interface || method.access & STATIC == 0)
                    && method.reference.name == wanted.reference.name
                    && method.params == wanted.params
            });
            search.advance(classes, current, interface_base, matched);
        }
        None
    }

    // A named lookup can return an earlier declaration before encountering
    // a broken inherited type. Enumeration must resolve the entire hierarchy.
    pub fn boundary<R>(
        &self,
        owner: u32,
        kind: Kind,
        public: bool,
        declared: bool,
        interfaces_first: bool,
        classes: &Classes<R>,
    ) -> Option<(BTreeSet<u32>, u32)> {
        if self.is_empty() {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut pending = vec![owner];
        while let Some(current) = pending.pop() {
            if let Some(&marker) = self.entries.get(&(current, kind, public)) {
                return Some((seen, marker));
            }
            if !seen.insert(current) || declared || kind == Kind::Constructor {
                continue;
            }
            let parent = classes
                .parent(current)
                .filter(|_| !classes.is_interface(current));
            if interfaces_first {
                pending.extend(parent);
            }
            pending.extend(classes.interfaces(current).iter().rev().copied());
            if !interfaces_first {
                pending.extend(parent);
            }
        }
        None
    }
}

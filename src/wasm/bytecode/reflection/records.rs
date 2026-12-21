use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{Classes, Kind, Layout, Member, Registry, Type, method_object};
use crate::{
    java::classfile::{MethodRef, RecordComponent},
    wasm::{
        bytecode::{
            Body, Signature, Value,
            classes::MissingRuntimeClass,
            concat::word,
            exceptions::{self, Builtin, LinkageFailure, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
        },
        dynamic_class::{CLASS_ID_BASE, ClassMetadata, descriptor_type_name},
    },
};

pub(in crate::wasm::bytecode) const ACCESSORS: [(&str, &str); 6] = [
    ("getName", "()Ljava/lang/String;"),
    ("getType", "()Ljava/lang/Class;"),
    ("getGenericSignature", "()Ljava/lang/String;"),
    ("getAccessor", "()Ljava/lang/reflect/Method;"),
    ("getDeclaringRecord", "()Ljava/lang/Class;"),
    ("toString", "()Ljava/lang/String;"),
];
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_OWNER: u32 = 4;
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_INDEX: u32 = ACCESSORS.len() as u32;

pub(in crate::wasm::bytecode) struct Records {
    component: u32,
    array: u32,
    by_owner: BTreeMap<u32, Components>,
}

type Components = Result<Vec<Component>, MissingType>;

impl Member {
    pub(super) fn is_record_accessor<R: Read + Seek>(&self, classes: &Classes<R>) -> bool {
        if self.kind != Kind::Method || !self.params.is_empty() {
            return false;
        }
        let Some(file) = classes.file(self.owner) else {
            return false;
        };
        file.record_components().is_some_and(|components| {
            components.iter().any(|component| {
                component.name == self.reference.name
                    && self.reference.descriptor.strip_prefix("()")
                        == Some(component.descriptor.as_str())
            })
        })
    }
}

pub(super) struct MissingType {
    no_class_def: u32,
    class_not_found: u32,
    type_name: u32,
    cause_name: u32,
}

impl MissingType {
    pub(super) fn new<R: Read + Seek>(name: &str, linker: &mut Linker<R>) -> Self {
        let cause = super::super::signature_resolution::missing_binary_name(name);
        Self {
            no_class_def: linker.exception(Builtin::NoClassDefFoundError),
            class_not_found: linker.exception(Builtin::ClassNotFoundException),
            type_name: word(name, linker),
            cause_name: word(&cause, linker),
        }
    }

    pub(super) fn emit(&self, cause: u32, code: &mut Vec<W<'static>>) {
        code.extend(exceptions::new_throwable(
            self.class_not_found,
            W::RefNull(NULL_REF),
            W::Call(self.cause_name),
            true,
        ));
        code.push(W::LocalSet(cause));
        code.extend(exceptions::new_throwable(
            self.no_class_def,
            W::LocalGet(cause),
            W::Call(self.type_name),
            true,
        ));
        code.push(W::Throw(TAG));
    }
}

struct Component {
    name: u32,
    mirror: u32,
    signature: Option<u32>,
    accessor: Option<u32>,
    owner: u32,
    display: u32,
}

impl Records {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            component: linker.builtin_instance(Builtin::RecordComponent),
            array: linker
                .classes
                .load("[Ljava/lang/reflect/RecordComponent;")?,
            by_owner: BTreeMap::new(),
        })
    }

    pub(super) fn scan<R: Read + Seek>(
        &mut self,
        owner: u32,
        registry: &mut Registry,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if self.by_owner.contains_key(&owner) {
            return Ok(());
        }
        // The Record attribute gives the exact declared accessor, including
        // its return descriptor. A covariant bridge has a different return.
        let accessor = |component: &RecordComponent, linker: &mut Linker<R>| {
            let target = MethodRef {
                class: linker.classes.name(owner).to_owned(),
                name: component.name.clone(),
                descriptor: format!("(){}", component.descriptor),
            };
            registry.handle_member(owner, Kind::Method, &target, linker)
        };
        if let Some(components) = Self::link_components(owner, accessor, linker)? {
            self.by_owner.insert(owner, components);
        }
        Ok(())
    }

    fn link_components<R: Read + Seek>(
        owner: u32,
        mut accessor: impl FnMut(&RecordComponent, &mut Linker<R>) -> Result<Option<u32>>,
        linker: &mut Linker<R>,
    ) -> Result<Option<Components>> {
        let Some(file) = linker.classes.file(owner) else {
            return Ok(None);
        };
        let Some(components) = file.record_components() else {
            return Ok(None);
        };
        let owner_mirror = linker.class_mirror(owner).1;
        let mut metadata = Vec::with_capacity(components.len());
        for component in components {
            let mut descriptor = component.descriptor.as_str();
            let kind = match Type::parse(&mut descriptor, linker) {
                Ok(kind) => kind,
                Err(error) => {
                    let Some(missing) = error
                        .downcast_ref::<LinkageFailure>()
                        .filter(|failure| failure.class == Builtin::NoClassDefFoundError)
                        .and_then(|failure| failure.message.as_deref())
                        .or_else(|| {
                            error
                                .downcast_ref::<MissingRuntimeClass>()
                                .map(|failure| failure.0.as_str())
                        })
                    else {
                        return Err(error);
                    };
                    let descriptor = component.descriptor.as_str();
                    let element = descriptor.trim_start_matches('[');
                    let name = if descriptor.starts_with('[')
                        && element
                            .strip_prefix('L')
                            .and_then(|name| name.strip_suffix(';'))
                            == Some(missing)
                    {
                        descriptor
                    } else {
                        missing
                    };
                    // A record can be loaded before its component types are resolved.
                    // Raise the deferred error only when its components are requested.
                    return Ok(Some(Err(MissingType::new(name, linker))));
                }
            };
            ensure!(
                descriptor.is_empty() && kind.value().is_some(),
                "invalid record component type"
            );
            let display = format!(
                "{} {}",
                descriptor_type_name(&component.descriptor),
                component.name
            );
            metadata.push(Component {
                name: word(&component.name, linker),
                mirror: kind.mirror(linker),
                signature: component
                    .signature
                    .as_ref()
                    .map(|signature| word(signature, linker)),
                accessor: accessor(component, linker)?,
                owner: owner_mirror,
                display: word(&display, linker),
            });
        }
        Ok(Some(Ok(metadata)))
    }

    pub(super) fn emit(
        &self,
        layout: Layout,
        read_defined: Option<u32>,
        code: &mut Vec<W<'static>>,
    ) {
        layout.class_index(0, code);
        code.push(W::LocalSet(1));
        if let Some(read_defined) = read_defined {
            code.extend([
                W::LocalGet(1),
                W::I32Const(CLASS_ID_BASE),
                W::I32GeS,
                W::LocalGet(1),
                W::I32Const(i32::MAX),
                W::I32Ne,
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::I32Const(ClassMetadata::RecordComponents as i32),
                W::Call(read_defined),
                W::Return,
                W::End,
            ]);
        }
        for (&owner, components) in &self.by_owner {
            code.extend([
                W::LocalGet(1),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            self.emit_components(components, 2, code, |_, component, code| {
                if let Some(id) = component.accessor {
                    method_object(
                        Kind::Method,
                        layout.member_types[Kind::Method as usize].0,
                        id,
                        layout.member_factories[Kind::Method as usize],
                        code,
                    );
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
            });
            code.extend([W::Return, W::End]);
        }
        code.push(W::RefNull(NULL_REF));
    }

    fn emit_components(
        &self,
        components: &Components,
        cause: u32,
        code: &mut Vec<W<'static>>,
        mut accessor: impl FnMut(usize, &Component, &mut Vec<W<'static>>),
    ) {
        let components = match components {
            Ok(components) => components,
            Err(missing) => return missing.emit(cause, code),
        };
        for (index, component) in components.iter().enumerate() {
            code.extend([
                W::Call(component.name),
                W::Call(component.mirror),
                component.signature.map_or(W::RefNull(NULL_REF), W::Call),
            ]);
            accessor(index, component, code);
            code.extend([
                W::Call(component.owner),
                W::Call(component.display),
                W::I32Const(index as i32),
                W::StructNew(self.component),
            ]);
        }
        code.push(W::ArrayNewFixed {
            array_type_index: self.array,
            array_size: components.len() as u32,
        });
    }

    pub(in crate::wasm::bytecode) fn defined_entry<R: Read + Seek>(
        class: u32,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let records = Self::new(linker)?;
        let mut code = Vec::new();
        if let Some(components) = Self::link_components(class, |_, _| Ok(None), linker)? {
            let accessor = linker.defined_record_accessor();
            records.emit_components(&components, 0, &mut code, |index, component, code| {
                code.extend([
                    W::Call(component.owner),
                    W::Call(component.name),
                    W::Call(component.mirror),
                    W::I32Const(index as i32),
                    W::Call(accessor),
                ]);
            });
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.push(W::End);
        Ok((
            Signature {
                params: Vec::new(),
                result: Some(Value::Ref(records.array)),
            },
            Body::new([PAYLOAD], code),
        ))
    }
}

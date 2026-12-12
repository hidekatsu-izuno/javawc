use std::{
    cell::RefCell,
    collections::HashMap,
    io::{Read, Seek},
    rc::Rc,
};

use crate::java::classfile::{
    ClassFile, Method, MethodRef, TypeAnnotation,
    signatures::{self, ClassSignature, MethodSignature},
};

use super::{Failure, Linked, Linker};

pub(super) type Annotations = Option<Rc<[TypeAnnotation]>>;

#[derive(Default)]
pub(super) struct Metadata {
    classes: RefCell<HashMap<u32, Linked<Option<Rc<ClassSignature>>>>>,
    methods: RefCell<HashMap<u32, Option<usize>>>,
    signatures: HashMap<u32, Linked<Option<Rc<MethodSignature>>>>,
    class_annotations: RefCell<HashMap<u32, Linked<Annotations>>>,
    method_annotations: RefCell<HashMap<u32, Linked<Annotations>>>,
}

impl Metadata {
    pub(super) fn class_signature<R: Read + Seek>(
        &self,
        class: u32,
        linker: &Linker<R>,
    ) -> Linked<Option<Rc<ClassSignature>>> {
        self.classes
            .borrow_mut()
            .entry(class)
            .or_insert_with(|| {
                let parse = |signature: &str| {
                    signatures::class(signature)
                        .map(Rc::new)
                        .ok_or(Failure::Format)
                };
                linker
                    .classes
                    .file(class)
                    .and_then(|file| file.signature.as_deref().map(parse))
                    .or_else(|| {
                        let name = linker.classes.builtin(class)?.name();
                        crate::wasm::platform_class_signature(name, linker.classes.target_release())
                            .map(parse)
                    })
                    .transpose()
            })
            .clone()
    }

    pub(super) fn method<'a>(
        &self,
        id: u32,
        reference: &MethodRef,
        file: &'a ClassFile,
    ) -> Option<&'a Method> {
        let index = *self.methods.borrow_mut().entry(id).or_insert_with(|| {
            file.methods.iter().position(|method| {
                method.name == reference.name && method.descriptor == reference.descriptor
            })
        });
        index.map(|index| &file.methods[index])
    }

    pub(super) fn method_signature<R: Read + Seek>(
        &mut self,
        id: u32,
        owner: u32,
        reference: &MethodRef,
        linker: &Linker<R>,
    ) -> Linked<Option<Rc<MethodSignature>>> {
        if let Some(signature) = self.signatures.get(&id) {
            return signature.clone();
        }
        let parse = |signature: &str| {
            signatures::method(signature)
                .map(Rc::new)
                .ok_or(Failure::Format)
        };
        let signature = linker
            .classes
            .file(owner)
            .and_then(|file| {
                self.method(id, reference, &file)
                    .and_then(|method| method.signature.as_deref())
                    .map(parse)
            })
            .or_else(|| {
                let owner = linker.classes.builtin(owner)?.name();
                super::super::super::super::declarations::platform_method_signature(
                    owner,
                    &reference.name,
                    &reference.descriptor,
                    linker.classes.target_release(),
                )
                .map(parse)
            })
            .transpose();
        self.signatures.insert(id, signature.clone());
        signature
    }

    pub(super) fn class_annotations(
        &self,
        id: u32,
        file: Option<&ClassFile>,
    ) -> Linked<Annotations> {
        self.class_annotations
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                file.map_or(Ok(None), |file| {
                    annotations(file, file.visible_type_annotations.as_deref())
                })
            })
            .clone()
    }

    pub(super) fn method_annotations(
        &self,
        id: u32,
        reference: &MethodRef,
        file: Option<&ClassFile>,
    ) -> Linked<Annotations> {
        self.method_annotations
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                file.map_or(Ok(None), |file| {
                    let attribute = self
                        .method(id, reference, file)
                        .and_then(|method| method.visible_type_annotations.as_deref());
                    annotations(file, attribute)
                })
            })
            .clone()
    }
}

fn annotations(file: &ClassFile, attribute: Option<&[u8]>) -> Linked<Annotations> {
    attribute
        .map(|attribute| {
            file.type_annotations(Some(attribute))
                .map(Rc::from)
                .map_err(|error| Failure::Annotation(error.to_string()))
        })
        .transpose()
}

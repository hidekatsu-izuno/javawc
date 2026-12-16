//! Link reflection members only when Bean.getInjectionPoints() is reachable.
//! Class discovery and lazy provider linking may add candidates in later rounds.
mod events;
mod sites;
use super::*;
use crate::wasm::bytecode::cdi::Class as C;
pub(in crate::wasm::bytecode) use events::EventPoints;
pub(in crate::wasm::bytecode) use sites::AnnotatedTypes;
use sites::{Sites, cast};
use std::collections::HashMap;

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Points {
    indices: HashMap<(u32, Option<MethodRef>, Vec<Argument>), i32>,
    pending: Vec<(i32, u32, Option<MethodRef>, Vec<Argument>)>,
    code: Vec<W<'static>>,
}

impl Points {
    pub(super) fn register(
        &mut self,
        class: u32,
        producer: Option<MethodRef>,
        args: Vec<Argument>,
    ) -> i32 {
        let key = (class, producer, args);
        if let Some(&id) = self.indices.get(&key) {
            return id;
        }
        let id = self.indices.len() as i32;
        self.pending.push((id, class, key.1.clone(), key.2.clone()));
        self.indices.insert(key, id);
        id
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        for (id, class, producer, args) in self.pending.drain(..) {
            let array = l.classes.load("[Ljava/lang/Object;")?;
            let c = &mut self.code;
            c.extend([
                W::LocalGet(1),
                W::I32Const(id),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            let mut count = 0;
            if let Some(target) = producer {
                if target.descriptor.starts_with('(') {
                    let owner = l.classes.load(&target.class)?;
                    let (_, signature) = producer::metadata(owner, &target, l)?;
                    let Some(sites) = Sites::build(owner, Some(owner), array, l, c)? else {
                        c.push(W::End);
                        continue;
                    };
                    count = callable(
                        owner,
                        owner,
                        &target,
                        &sites,
                        signature.as_deref(),
                        &generics::Bindings::default(),
                        array,
                        l,
                        c,
                    )?;
                }
            } else {
                let Some(sites) = Sites::build(class, Some(class), array, l, c)? else {
                    c.push(W::End);
                    continue;
                };
                let mut current = Some(class);
                while let Some(owner) = current {
                    current = l.classes.parent(owner);
                    let Some(file) = l.classes.file(owner) else {
                        continue;
                    };
                    let bindings = generics::Bindings::for_owner(class, &args, owner, l)?;
                    let name = l.classes.name(owner).to_owned();
                    for field in &file.fields {
                        let annotations = l.bean_discovery.member_annotations(
                            class,
                            &file,
                            &field.name,
                            &field.descriptor,
                        )?;
                        if !injected(&annotations) {
                            continue;
                        }
                        let target = MethodRef {
                            class: name.clone(),
                            name: field.name.clone(),
                            descriptor: field.descriptor.clone(),
                        };
                        sites.load(&target, array, c)?;
                        let site = l.builtin_instance(Builtin::Cdi(C::FieldSite));
                        c.extend([
                            W::LocalTee(CALLABLE),
                            cast(site),
                            W::StructGet {
                                struct_type_index: site,
                                field_index: 0,
                            },
                            W::LocalSet(MEMBER),
                        ]);
                        let mut ty = signatures::field(
                            field.signature.as_deref().unwrap_or(&field.descriptor),
                        )
                        .context("invalid CDI field signature")?;
                        bindings.apply(&mut ty)?;
                        point(
                            Some((class, &target)),
                            owner,
                            &ty,
                            &annotations,
                            None,
                            field.access & TRANSIENT != 0,
                            array,
                            l,
                            c,
                        )?;
                        count += 1;
                    }
                    for method in &file.methods {
                        if method.name == CONSTRUCTOR {
                            if owner != class {
                                continue;
                            }
                        } else if method.access & crate::java::classfile::SYNTHETIC != 0
                            || overridden(
                                class,
                                owner,
                                &method.name,
                                &method.descriptor,
                                method.access,
                                l,
                            )
                        {
                            continue;
                        }
                        if !injected(&l.bean_discovery.member_annotations(
                            class,
                            &file,
                            &method.name,
                            &method.descriptor,
                        )?) {
                            continue;
                        }
                        let target = MethodRef {
                            class: name.clone(),
                            name: method.name.clone(),
                            descriptor: method.descriptor.clone(),
                        };
                        count += callable(
                            class,
                            owner,
                            &target,
                            &sites,
                            method.signature.as_deref(),
                            &bindings,
                            array,
                            l,
                            c,
                        )?;
                    }
                }
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: count,
                },
                W::Return,
                W::End,
            ]);
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut code = std::mem::take(&mut self.code);
        code.extend([W::Unreachable, W::End]);
        (
            Signature {
                params: vec![Value::Ref(OBJECT), Value::Int],
                result: Some(Value::Ref(OBJECT)),
            },
            Body::new([PAYLOAD; 8], code),
        )
    }
}

const MEMBER: u32 = 2;
const CALLABLE: u32 = 3;
const PARAMETERS: u32 = 4;
const TYPE: u32 = 5;

pub(super) fn emit_type<R: Read + Seek>(
    owner: u32,
    ty: &Type,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    l.typed_references.register(ty);
    let mut plan = std::mem::take(&mut l.generic_queries);
    let result = plan.bean_type(ty, owner, l);
    l.generic_queries = plan;
    c.extend(result?);
    Ok(())
}

fn callable<R: Read + Seek>(
    class: u32,
    owner: u32,
    target: &MethodRef,
    sites: &Sites,
    signature: Option<&str>,
    bindings: &generics::Bindings,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    let mut sig = signatures::method(signature.unwrap_or(&target.descriptor))
        .context("invalid CDI executable signature")?;
    let count = sig.formals.len() as u32;
    if count == 0 {
        return Ok(0);
    }
    let file = l.classes.file(owner).context("missing CDI callable")?;
    let annotations =
        l.bean_discovery
            .parameter_annotations(class, &file, &target.name, &target.descriptor)?;
    sites.load(target, array, c)?;
    let site = l.builtin_instance(Builtin::Cdi(if target.name == CONSTRUCTOR {
        C::ConstructorSite
    } else {
        C::MethodSite
    }));
    c.extend([
        W::LocalTee(CALLABLE),
        cast(site),
        W::StructGet {
            struct_type_index: site,
            field_index: 0,
        },
        W::LocalSet(MEMBER),
        W::LocalGet(CALLABLE),
        cast(site),
        W::StructGet {
            struct_type_index: site,
            field_index: 3,
        },
        W::LocalSet(PARAMETERS),
    ]);
    for (index, ty) in sig.formals.iter_mut().enumerate() {
        bindings.apply(ty)?;
        let annotations = annotations
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        point(
            Some((class, target)),
            owner,
            ty,
            annotations,
            Some(index as i32),
            false,
            array,
            l,
            c,
        )?;
    }
    Ok(count)
}

pub(super) fn slot<R: Read + Seek>(
    class: u32,
    target: &MethodRef,
    position: Option<usize>,
    l: &mut Linker<R>,
) -> Result<Option<u32>> {
    if !event::observes_points(class, l)? {
        return Ok(None);
    }
    let key = (class, target.clone(), position);
    if let Some(&slot) = l.bean_discovery.point_overrides.get(&key) {
        return Ok(Some(slot));
    }
    let slot = l.global(Value::Ref(OBJECT));
    l.bean_discovery.point_overrides.insert(key, slot);
    Ok(Some(slot))
}

fn point<R: Read + Seek>(
    declaration: Option<(u32, &MethodRef)>,
    owner: u32,
    ty: &Type,
    annotations: &[RuntimeAnnotation],
    position: Option<i32>,
    transient: bool,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let binding = if let Some((class, target)) = declaration {
        slot(class, target, position.map(|i| i as usize), l)?
    } else {
        None
    };
    if let Some(slot) = binding {
        let cell = l.builtin_instance(Builtin::Cdi(C::FactoryBinding));
        c.extend([
            W::GlobalGet(slot),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(cell),
            W::GlobalSet(slot),
            W::End,
        ]);
        let read = || {
            [
                W::GlobalGet(slot),
                cast(cell),
                W::StructGet {
                    struct_type_index: cell,
                    field_index: 0,
                },
            ]
        };
        c.extend(read());
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
        c.extend(read());
        c.push(W::Else);
    }
    c.push(W::LocalGet(0));
    emit_type(owner, ty, l, c)?;
    c.push(W::LocalGet(MEMBER));
    if let Some(index) = position {
        c.extend([
            W::LocalGet(PARAMETERS),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
    } else {
        c.push(W::LocalGet(CALLABLE));
    }
    qualifiers::point(annotations, array, l, c)?;
    let delegate = annotations
        .iter()
        .any(|a| a.descriptor == "Ljakarta/decorator/Delegate;");
    c.extend([
        W::I32Const(i32::from(delegate)),
        W::I32Const(i32::from(transient)),
        binding.map(W::GlobalGet).unwrap_or(W::RefNull(NULL_REF)),
        W::StructNew(l.builtin_instance(Builtin::Cdi(C::Point))),
    ]);
    if binding.is_some() {
        c.push(W::End);
    }
    Ok(())
}

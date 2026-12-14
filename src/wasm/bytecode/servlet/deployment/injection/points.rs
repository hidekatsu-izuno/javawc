//! Link reflection members only when Bean.getInjectionPoints() is reachable.
//! Class discovery and lazy provider linking may add candidates in later rounds.
use super::*;
use crate::wasm::bytecode::cdi::Class as C;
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
                    let (access, signature) = producer::metadata(owner, &target, l)?;
                    count = callable(
                        owner,
                        &target,
                        access,
                        signature.as_deref(),
                        &generics::Bindings::default(),
                        array,
                        l,
                        c,
                    )?;
                }
            } else {
                let mut child_methods = std::collections::HashSet::new();
                let mut current = Some(class);
                while let Some(owner) = current {
                    current = l.classes.parent(owner);
                    let Some(file) = l.classes.file(owner) else {
                        continue;
                    };
                    let bindings = generics::Bindings::for_owner(class, &args, owner, l)?;
                    let name = l.classes.name(owner).to_owned();
                    for field in &file.fields {
                        let annotations =
                            file.runtime_member_annotations(&field.name, &field.descriptor, true)?;
                        if !injected(&annotations) {
                            continue;
                        }
                        let target = MethodRef {
                            class: name.clone(),
                            name: field.name.clone(),
                            descriptor: field.descriptor.clone(),
                        };
                        l.injection_member(owner, &target, c)?;
                        c.push(W::LocalSet(MEMBER));
                        let mut ty = signatures::field(
                            field.signature.as_deref().unwrap_or(&field.descriptor),
                        )
                        .context("invalid CDI field signature")?;
                        bindings.apply(&mut ty)?;
                        point(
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
                        } else if method.access & (PRIVATE | STATIC) == 0
                            && !child_methods
                                .insert((method.name.clone(), method.descriptor.clone()))
                        {
                            continue;
                        }
                        if !injected(&file.runtime_member_annotations(
                            &method.name,
                            &method.descriptor,
                            false,
                        )?) {
                            continue;
                        }
                        let target = MethodRef {
                            class: name.clone(),
                            name: method.name.clone(),
                            descriptor: method.descriptor.clone(),
                        };
                        count += callable(
                            owner,
                            &target,
                            method.access,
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
            Body::new([PAYLOAD; 4], code),
        )
    }
}

const MEMBER: u32 = 2;
const CALLABLE: u32 = 3;
const PARAMETERS: u32 = 4;
const TYPE: u32 = 5;

fn emit_type<R: Read + Seek>(
    owner: u32,
    ty: &Type,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let mut plan = std::mem::take(&mut l.generic_queries);
    let result = plan.bean_type(ty, owner, l);
    l.generic_queries = plan;
    c.extend(result?);
    Ok(())
}

fn callable<R: Read + Seek>(
    owner: u32,
    target: &MethodRef,
    access: u16,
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
    let annotations = l
        .classes
        .file(owner)
        .context("missing CDI callable")?
        .runtime_parameter_annotations(&target.name, &target.descriptor)?
        .unwrap_or_default();
    l.injection_member(owner, target, c)?;
    c.push(W::LocalTee(MEMBER));
    let site = if target.name == CONSTRUCTOR {
        c.push(W::Call(l.class_mirror(owner).1));
        C::ConstructorSite
    } else {
        bindings.apply(&mut sig.result)?;
        emit_type(owner, &sig.result, l, c)?;
        C::MethodSite
    };
    c.extend([
        W::I32Const(i32::from(access & STATIC != 0)),
        W::I32Const(count as i32),
        W::ArrayNewDefault(array),
        W::LocalTee(PARAMETERS),
        W::StructNew(l.builtin_instance(Builtin::Cdi(site))),
        W::LocalSet(CALLABLE),
    ]);
    for (index, ty) in sig.formals.iter_mut().enumerate() {
        bindings.apply(ty)?;
        let annotations = annotations
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        point(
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

fn point<R: Read + Seek>(
    owner: u32,
    ty: &Type,
    annotations: &[RuntimeAnnotation],
    position: Option<i32>,
    transient: bool,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(0));
    emit_type(owner, ty, l, c)?;
    c.extend([W::LocalTee(TYPE), W::LocalGet(MEMBER)]);
    if let Some(index) = position {
        c.extend([
            W::LocalGet(PARAMETERS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(index),
            W::LocalGet(MEMBER),
            W::LocalGet(TYPE),
            W::I32Const(index),
            W::LocalGet(CALLABLE),
            W::StructNew(l.builtin_instance(Builtin::Cdi(C::ParameterSite))),
            W::ArraySet(array),
            W::LocalGet(PARAMETERS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
    } else {
        c.extend([
            W::LocalGet(MEMBER),
            W::LocalGet(TYPE),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(Builtin::Cdi(C::FieldSite))),
        ]);
    }
    qualifiers::point(annotations, array, l, c)?;
    let delegate = annotations
        .iter()
        .any(|a| a.descriptor == "Ljakarta/decorator/Delegate;");
    c.extend([
        W::I32Const(i32::from(delegate)),
        W::I32Const(i32::from(transient)),
        W::StructNew(l.builtin_instance(Builtin::Cdi(C::Point))),
    ]);
    Ok(())
}

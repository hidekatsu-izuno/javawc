//! Resolve an emitter's original injection point only when EventMetadata
//! requests it. Selected and asynchronous emitters retain the same site id.
use super::*;

struct Site {
    id: i32,
    member: MethodRef,
    position: Option<usize>,
    ty: Type,
    annotations: Vec<RuntimeAnnotation>,
    transient: bool,
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct EventPoints {
    indices: HashMap<(Bean, MethodRef, Option<usize>), i32>,
    pending: Vec<(Bean, Vec<Site>)>,
    manager_requested: bool,
    manager_emitted: bool,
    code: Vec<W<'static>>,
}

impl EventPoints {
    pub(in crate::wasm::bytecode::servlet::deployment::injection) fn manager(&mut self) -> i32 {
        // Reserve a site distinct from all reflected members and lifecycle events.
        self.manager_requested = true;
        -2
    }

    pub(in crate::wasm::bytecode::servlet::deployment::injection) fn register(
        &mut self,
        bean: Bean,
        member: &MethodRef,
        position: Option<usize>,
        ty: &Type,
        annotations: &[RuntimeAnnotation],
        transient: bool,
    ) -> i32 {
        let key = (bean, member.clone(), position);
        if let Some(&id) = self.indices.get(&key) {
            return id;
        }
        let id = self.indices.len() as i32;
        let site = Site {
            id,
            member: member.clone(),
            position,
            ty: ty.clone(),
            annotations: annotations.to_vec(),
            transient,
        };
        // Preserve registration order even when several classes are interleaved.
        if let Some((_, sites)) = self.pending.iter_mut().find(|(bean, _)| bean == &key.0) {
            sites.push(site);
        } else {
            self.pending.push((key.0.clone(), vec![site]));
        }
        self.indices.insert(key, id);
        id
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        if self.manager_requested && !self.manager_emitted {
            let c = &mut self.code;
            let null = W::RefNull(NULL_REF);
            c.extend([
                W::LocalGet(1),
                W::I32Const(-2),
                W::I32Eq,
                W::If(BlockType::Empty),
                null.clone(),
            ]);
            let signature =
                signatures::field("Ljakarta/enterprise/event/Event<Ljava/lang/Object;>;").unwrap();
            emit_type(OBJECT, &signature, l, c)?;
            c.extend([
                null.clone(),
                null,
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load("[Ljava/lang/Object;")?),
                W::I32Const(0),
                W::I32Const(0),
                W::RefNull(NULL_REF),
                W::StructNew(l.builtin_instance(Builtin::Cdi(C::Point))),
                W::Return,
                W::End,
            ]);
            self.manager_emitted = true;
        }
        for (bean, group) in self.pending.drain(..) {
            let c = &mut self.code;
            // Build the declaring hierarchy once per bean, only in the
            // matching branch. A producer's members belong to its owner.
            for (i, site) in group.iter().enumerate() {
                c.extend([W::LocalGet(1), W::I32Const(site.id), W::I32Eq]);
                if i != 0 {
                    c.push(W::I32Or);
                }
            }
            c.push(W::If(BlockType::Empty));
            super::super::event_descriptor(&bean, l, c)?;
            c.push(W::LocalSet(0));
            let class = match &bean.producer {
                Some(producer) => l.classes.load(&producer.class)?,
                None => bean.class,
            };
            let array = l.classes.load("[Ljava/lang/Object;")?;
            let Some(sites) = Sites::build(class, Some(class), array, l, c)? else {
                c.push(W::End);
                continue;
            };
            for site in group {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(site.id),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                sites.load(&site.member, array, c)?;
                let kind = match site.position {
                    None => C::FieldSite,
                    Some(_) if site.member.name == CONSTRUCTOR => C::ConstructorSite,
                    Some(_) => C::MethodSite,
                };
                let layout = l.builtin_instance(Builtin::Cdi(kind));
                c.extend([
                    W::LocalTee(CALLABLE),
                    cast(layout),
                    W::StructGet {
                        struct_type_index: layout,
                        field_index: 0,
                    },
                    W::LocalSet(MEMBER),
                ]);
                if site.position.is_some() {
                    c.extend([
                        W::LocalGet(CALLABLE),
                        cast(layout),
                        W::StructGet {
                            struct_type_index: layout,
                            field_index: 3,
                        },
                        W::LocalSet(PARAMETERS),
                    ]);
                }
                let owner = l.classes.load(&site.member.class)?;
                point(
                    None,
                    owner,
                    &site.ty,
                    &site.annotations,
                    site.position.map(|i| i as i32),
                    site.transient,
                    array,
                    l,
                    c,
                )?;
                c.extend([W::Return, W::End]);
            }
            c.push(W::End);
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut code = std::mem::take(&mut self.code);
        // Container lifecycle events use -1 and have no injection point.
        code.extend([W::RefNull(NULL_REF), W::End]);
        (
            Signature {
                params: vec![Value::Ref(OBJECT), Value::Int],
                result: Some(Value::Ref(OBJECT)),
            },
            Body::new([PAYLOAD; 8], code),
        )
    }
}

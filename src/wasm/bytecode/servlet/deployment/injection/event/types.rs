//! Link only the runtime classes that can change generic event dispatch.
//! Keep qualifier matching and the selection chain on the original emitter.
use super::*;
use std::collections::BTreeSet;

struct Plan {
    declared: u32,
    arguments: Vec<Argument>,
    matches: Vec<bool>,
    examined: usize,
    code: Code,
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct EventTypes {
    plans: Vec<Plan>,
    seen: BTreeSet<u32>,
    classes: Vec<u32>,
}

impl EventTypes {
    pub(super) fn register(
        &mut self,
        declared: u32,
        arguments: &[Argument],
        matches: Vec<bool>,
    ) -> i32 {
        if let Some(index) = self
            .plans
            .iter()
            .position(|p| p.declared == declared && p.arguments == arguments)
        {
            return index as i32;
        }
        let id = self.plans.len() as i32;
        self.plans.push(Plan {
            declared,
            arguments: arguments.to_vec(),
            matches,
            examined: 0,
            code: vec![],
        });
        id
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        allocated: &[u32],
        l: &mut Linker<R>,
    ) -> Result<()> {
        if self.plans.is_empty() {
            return Ok(());
        }
        // Each plan has a cursor over one shared allocation history. Plans
        // introduced by late-linked providers also see earlier allocations.
        if allocated.len() != self.seen.len() {
            self.classes
                .extend(allocated.iter().copied().filter(|id| self.seen.insert(*id)));
        }
        let observers = observers(l)?;
        let metadata = observers.iter().any(Observer::needs_metadata);
        for plan in &mut self.plans {
            let remaining = &self.classes[plan.examined..];
            plan.examined = self.classes.len();
            for &runtime in remaining {
                if runtime == plan.declared || !l.classes.is_assignable(runtime, plan.declared) {
                    continue;
                }
                let Some(args) = infer::arguments(runtime, plan.declared, &plan.arguments, l)?
                else {
                    continue;
                };
                let mut changes = Vec::new();
                let mut offset = 0;
                for (observer, &previous) in observers.iter().zip(&plan.matches) {
                    let required = &observer.request;
                    if !required.arguments.is_empty()
                        && l.classes.is_assignable(runtime, required.ty)
                    {
                        let actual = generics::arguments(runtime, &args, required.ty, l)?;
                        let matches = generics::matches_arguments(&actual, &required.arguments, l)?;
                        if matches != previous {
                            changes.push((offset, matches));
                        }
                    }
                    offset += 1 + observer.qualifiers.len() as i32;
                }
                let generic = metadata && !args.is_empty();
                if changes.is_empty() && !generic {
                    continue;
                }
                let c = &mut plan.code;
                let emitter = l.builtin_instance(EMITTER);
                c.extend([
                    W::LocalGet(1),
                    W::Call(l.class_mirror(runtime).1),
                    W::RefEq,
                    W::If(E),
                ]);
                field(emitter, 0, 0, c);
                if !changes.is_empty() {
                    // Never modify the shared flags. A later fire may carry a different subclass.
                    let flags = l.classes.load("[I")?;
                    c.extend([
                        W::LocalSet(3),
                        W::I32Const(offset),
                        W::ArrayNewDefault(flags),
                        W::LocalTee(4),
                        cast(flags),
                        W::I32Const(0),
                        W::LocalGet(3),
                        cast(flags),
                        W::I32Const(0),
                        W::I32Const(offset),
                        W::ArrayCopy {
                            array_type_index_dst: flags,
                            array_type_index_src: flags,
                        },
                    ]);
                    for (index, value) in changes {
                        c.extend([
                            W::LocalGet(4),
                            cast(flags),
                            W::I32Const(index),
                            W::I32Const(value as i32),
                            W::ArraySet(flags),
                        ]);
                    }
                    c.push(W::LocalGet(4));
                }
                field(emitter, 1, 0, c);
                field(emitter, 2, 0, c);
                c.push(W::LocalGet(1));
                field(emitter, 4, 0, c);
                field(emitter, 5, 0, c);
                if generic {
                    let ty = Type::Class {
                        name: l.classes.name(runtime).to_owned(),
                        arguments: args,
                        owner: None,
                    };
                    let mut queries = std::mem::take(&mut l.generic_queries);
                    let value = queries.bean_type(&ty, runtime, l);
                    l.generic_queries = queries;
                    c.extend(value?);
                } else {
                    c.push(NIL);
                }
                c.extend([W::I32Const(-1), W::StructNew(emitter), W::Return, W::End]);
            }
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut c = vec![];
        for (id, plan) in self.plans.iter_mut().enumerate() {
            if plan.code.is_empty() {
                continue;
            }
            c.extend([W::LocalGet(2), W::I32Const(id as i32), W::I32Eq, W::If(E)]);
            c.append(&mut plan.code);
            c.push(W::End);
        }
        c.extend([W::LocalGet(0), W::End]);
        (
            Signature {
                params: vec![Value::Ref(OBJECT), Value::Ref(OBJECT), Value::Int],
                result: Some(Value::Ref(OBJECT)),
            },
            Body::new([PAYLOAD; 2], c),
        )
    }
}

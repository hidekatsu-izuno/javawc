//! Link programmatic lookups against the same exposed type closure used by
//! Bean.getTypes(). Candidates are never instantiated during selection.
use super::*;
use std::collections::{HashMap, HashSet};

type Closure = Vec<(u32, Vec<Argument>)>;

struct Selection {
    raw: u32,
    arguments: Vec<Argument>,
    examined: usize,
    accepted: Vec<i32>,
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct InstanceTypes {
    indices: HashMap<(Closure, bool), i32>,
    closures: Vec<Closure>,
    restricted: Vec<(i32, Vec<u32>)>,
    raw_examined: usize,
    examined: HashSet<u32>,
    literals: Vec<(u32, Selection)>,
    wildcards: indexmap::IndexMap<Type, (Vec<W<'static>>, Selection)>,
}

impl InstanceTypes {
    pub(super) fn register(&mut self, types: Closure, restricted: bool) -> i32 {
        let key = (types, restricted);
        if let Some(&id) = self.indices.get(&key) {
            return id;
        }
        let id = self.closures.len() as i32;
        self.closures.push(key.0.clone());
        self.indices.insert(key, id);
        id
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        allocated: &[u32],
        literals: bool,
        l: &mut Linker<R>,
    ) -> Result<()> {
        if self.raw_examined < self.closures.len() {
            for ((types, restricted), &id) in &self.indices {
                if *restricted && id >= self.raw_examined as i32 {
                    self.restricted.push((
                        id,
                        types.iter().map(|(ty, _)| l.class_mirror(*ty).1).collect(),
                    ));
                }
            }
            self.restricted.sort_by_key(|(id, _)| *id);
            self.raw_examined = self.closures.len();
        }
        if literals {
            let base = l.classes.load("jakarta/enterprise/util/TypeLiteral")?;
            for &class in allocated {
                if !self.examined.insert(class) {
                    continue;
                }
                let Some(args) = generics::literal(class, base, l)? else {
                    continue;
                };
                let (raw, arguments) = generics::payload(&args, l)?;
                self.literals.push((
                    l.class_mirror(class).1,
                    Selection {
                        raw,
                        arguments: arguments.to_vec(),
                        examined: 0,
                        accepted: Vec::new(),
                    },
                ));
            }
        }
        Self::match_types(&self.closures, self.literals.iter_mut().map(|(_, q)| q), l)
    }

    fn match_types<'a, R: Read + Seek>(
        closures: &[Closure],
        selections: impl Iterator<Item = &'a mut Selection>,
        l: &mut Linker<R>,
    ) -> Result<()> {
        for literal in selections {
            for (id, types) in closures.iter().enumerate().skip(literal.examined) {
                for (ty, args) in types {
                    if *ty == literal.raw
                        && (literal.arguments.is_empty()
                            || generics::matches_arguments(args, &literal.arguments, l)?)
                    {
                        literal.accepted.push(id as i32);
                        break;
                    }
                }
            }
            literal.examined = closures.len();
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn raw_body(&mut self) -> (Signature, Body) {
        // Ordinary assignability was tested by the caller. Only restricted
        // closures need an additional check for select(Class).
        let mut c = Vec::new();
        for (id, mirrors) in &self.restricted {
            c.extend([
                W::LocalGet(1),
                W::I32Const(*id),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(0),
            ]);
            for &mirror in mirrors {
                c.extend([W::LocalGet(0), W::Call(mirror), W::RefEq, W::I32Or]);
            }
            c.extend([W::Return, W::End]);
        }
        c.extend([W::I32Const(1), W::End]);
        predicate(c)
    }

    // Capture the actual reflection constructor so a Field and a TypeLiteral
    // yielding equal ParameterizedTypes use the same CDI assignability rules.
    pub(in crate::wasm::bytecode) fn reflect(&mut self, ty: &Type, raw: u32, code: &[W<'static>]) {
        let Type::Class { arguments, .. } = ty else {
            return;
        };
        if arguments.iter().all(|a| matches!(a, Argument::Exact(_))) || !generics::concrete(ty) {
            return;
        }
        self.wildcards.entry(ty.clone()).or_insert_with(|| {
            (
                code.to_vec(),
                Selection {
                    raw,
                    arguments: arguments.clone(),
                    examined: 0,
                    accepted: vec![],
                },
            )
        });
    }

    pub(in crate::wasm::bytecode) fn expand_wildcards<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        Self::match_types(
            &self.closures,
            self.wildcards.values_mut().map(|(_, q)| q),
            l,
        )
    }

    pub(in crate::wasm::bytecode) fn wildcard_body(&mut self, equals: u32) -> (Signature, Body) {
        let mut c = Vec::new();
        for (value, selection) in self.wildcards.values_mut() {
            if selection.accepted.is_empty() {
                continue;
            }
            c.push(W::LocalGet(0));
            c.append(value);
            c.push(W::Call(equals));
            selection.emit(&mut c);
        }
        c.extend([W::I32Const(0), W::End]);
        predicate(c)
    }

    pub(in crate::wasm::bytecode) fn literal_body(&mut self) -> (Signature, Body) {
        let mut c = Vec::new();
        for (mirror, selection) in &self.literals {
            c.extend([W::LocalGet(0), W::Call(*mirror), W::RefEq]);
            selection.emit(&mut c);
        }
        c.extend([W::I32Const(0), W::End]);
        predicate(c)
    }
}

impl Selection {
    fn emit(&self, c: &mut Vec<W<'static>>) {
        c.extend([W::If(BlockType::Empty), W::I32Const(0)]);
        for &id in &self.accepted {
            c.extend([W::LocalGet(1), W::I32Const(id), W::I32Eq, W::I32Or]);
        }
        c.extend([W::Return, W::End]);
    }
}

fn predicate(code: Vec<W<'static>>) -> (Signature, Body) {
    (
        Signature {
            params: vec![Value::Ref(OBJECT), Value::Int],
            result: Some(Value::Int),
        },
        Body::new([], code),
    )
}

//! Keep one effective declaration per constrained override. The same plan
//! feeds metadata queries and validation, including calls via a base Method.
use super::*;
use crate::java::classfile::{PRIVATE, PROTECTED, PUBLIC};

pub(super) fn merge<R: Read + Seek>(methods: &mut [Executable], l: &mut Linker<R>) -> Result<()> {
    let mut signatures = std::collections::HashMap::new();
    let mut edges = Vec::new();
    for (i, m) in methods.iter().enumerate() {
        if m.ctor || m.access & PRIVATE != 0 {
            continue;
        }
        for params in m.signatures() {
            let signature = (&m.name, params);
            let earlier: &mut Vec<usize> = signatures.entry(signature).or_default();
            for &j in earlier.iter() {
                let n = &methods[j];
                let a = l.classes.load(&m.owner)?;
                let b = l.classes.load(&n.owner)?;
                if a == b {
                    continue;
                }
                if l.classes.is_assignable(a, b) && visible(n, m) {
                    edges.push((i, j, a));
                } else if l.classes.is_assignable(b, a) && visible(m, n) {
                    edges.push((j, i, b));
                }
            }
            earlier.push(i);
        }
    }
    edges.sort_unstable();
    edges.dedup();
    // All transitive pairs are present. Snapshot just the participating
    // declarations so a grandparent is never inherited via two paths.
    let mut sources = std::collections::HashMap::new();
    for &(_, parent, ty) in &edges {
        methods[parent].overrides.push(ty);
        sources.entry(parent).or_insert_with(|| {
            let m = &methods[parent];
            (m.params.clone(), m.cross.clone(), m.result.clone())
        });
    }
    for (child, parent, _) in edges {
        let m = &mut methods[child];
        let (params, cross, result) = &sources[&parent];
        for (p, inherited) in m.params.iter_mut().zip(params) {
            if inherited.constrained() || cross.constrained() {
                p.name.clone_from(&inherited.name);
            }
            p.inherit(inherited);
        }
        m.cross.inherit(cross);
        m.result.inherit(result);
    }
    Ok(())
}

fn visible(parent: &Executable, child: &Executable) -> bool {
    accessible(parent.access, &parent.owner, &child.owner)
}

fn accessible(access: u16, parent: &str, child: &str) -> bool {
    access & (PUBLIC | PROTECTED) != 0
        || parent.rsplit_once('/').map(|p| p.0) == child.rsplit_once('/').map(|p| p.0)
}

impl Part {
    fn inherit(&mut self, other: &Self) {
        for rule in &other.rules {
            if !self.rules.contains(rule) {
                self.rules.push(rule.clone());
            }
        }
        for target in &other.targets {
            if let Some(existing) = self
                .targets
                .iter_mut()
                .find(|t| t.steps == target.steps && t.ty == target.ty)
            {
                for rule in &target.constraints {
                    if !existing.constraints.contains(rule) {
                        existing.constraints.push(rule.clone());
                    }
                }
            } else {
                self.targets.push(target.clone());
            }
        }
    }
}

impl Executable {
    pub(super) fn skip_overrides<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Code,
        receiver_type: impl Fn(&mut Code),
    ) -> Result<()> {
        for &ty in &self.overrides {
            c.push(W::Call(l.class_mirror(ty).1));
            receiver_type(c);
            c.extend([
                W::Call(virtual_call(
                    Builtin::Class,
                    "isAssignableFrom",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?),
                W::BrIf(0),
            ]);
        }
        Ok(())
    }
}

// Include declarations with no annotations. Adding a precondition to an
// unconstrained ancestor is just as invalid as changing an existing one.
#[derive(Default)]
pub(in crate::wasm::bytecode::bean_validation) struct Hierarchy {
    pub(super) bridges: Vec<bridges::Bridge>,
    pub(super) parents: std::collections::HashMap<String, Vec<String>>,
    children: std::collections::HashMap<String, Vec<String>>,
}

impl Hierarchy {
    pub(in crate::wasm::bytecode::bean_validation) fn record(
        &mut self,
        file: &crate::java::classfile::ClassFile,
    ) {
        self.bridges.extend(
            file.methods
                .iter()
                .filter_map(|m| bridges::Bridge::read(file, m)),
        );
        for parent in file.super_class.iter().chain(&file.interfaces) {
            if parent == "java/lang/Object" {
                continue;
            }
            self.parents
                .entry(file.name.clone())
                .or_default()
                .push(parent.clone());
            self.children
                .entry(parent.clone())
                .or_default()
                .push(file.name.clone());
        }
    }

    pub(super) fn closure<'a>(
        edges: &'a std::collections::HashMap<String, Vec<String>>,
        start: &'a str,
    ) -> std::collections::BTreeSet<&'a str> {
        let mut seen = std::collections::BTreeSet::new();
        let mut todo = vec![start];
        while let Some(name) = todo.pop() {
            if seen.insert(name)
                && let Some(next) = edges.get(name)
            {
                todo.extend(next.iter().map(String::as_str));
            }
        }
        seen
    }

    pub(super) fn check<R: Read + Seek>(
        &self,
        methods: &[Executable],
        l: &mut Linker<R>,
        registry: &mut custom::Registry,
    ) -> Result<()> {
        let mut declarations = std::collections::HashMap::new();
        for m in methods.iter().filter(|m| !m.ctor) {
            declarations
                .entry((m.owner.as_str(), m.name.as_str()))
                .or_insert_with(Vec::new)
                .push(m);
        }
        for m in methods {
            if m.ctor || m.access & PRIVATE != 0 {
                continue;
            }
            let preconditions = m.cross.constrained() || m.params.iter().any(Part::constrained);
            let cascade = m.result.rules.iter().any(|r| r.descriptor == VALID);
            if !preconditions && !cascade {
                continue;
            }
            let signatures: Vec<_> = m
                .signatures()
                .map(|params| {
                    format!(
                        "({})",
                        params.into_iter().map(String::as_str).collect::<String>()
                    )
                })
                .collect();
            let ancestors = Self::closure(&self.parents, &m.owner);
            let descendants = Self::closure(&self.children, &m.owner);
            for &receiver in &descendants {
                for owner in Self::closure(&self.parents, receiver) {
                    if descendants.contains(owner) || owner.starts_with("java/") {
                        continue;
                    }
                    let base = ancestors.contains(owner);
                    // Invalid base declarations are checked once at their source.
                    // Descendants only add new conflicts through parallel interfaces.
                    if base && receiver != m.owner {
                        continue;
                    }
                    let inherited = declarations
                        .get(&(owner, m.name.as_str()))
                        .into_iter()
                        .flatten()
                        .find(|n| {
                            m.signatures()
                                .any(|args| n.params.iter().map(|p| &p.ty).eq(args))
                        });
                    if cascade
                        && base
                        && inherited
                            .is_some_and(|n| n.result.rules.iter().any(|r| r.descriptor == VALID))
                    {
                        registry.invalid.insert(m.owner.clone());
                    }
                    if !preconditions {
                        continue;
                    }
                    let Some(file) = l.classes.bean_file(owner) else {
                        continue;
                    };
                    if !file.methods.iter().any(|n| {
                        n.name == m.name
                            && signatures
                                .iter()
                                .any(|signature| n.descriptor.starts_with(signature))
                            && n.access & (STATIC | PRIVATE | SYNTHETIC) == 0
                            && accessible(n.access, owner, receiver)
                    }) {
                        continue;
                    }
                    if !base
                        || !inherited.is_some_and(|n| {
                            n.cross.same_rules(&m.cross)
                                && n.params.iter().zip(&m.params).all(|(a, b)| a.same_rules(b))
                        })
                    {
                        registry.invalid.insert(receiver.to_owned());
                    }
                }
            }
        }
        Ok(())
    }
}

impl Part {
    fn same_rules(&self, other: &Self) -> bool {
        // Override legality compares the annotations as declared, before
        // inherited interface groups are added for the receiving bean.
        let same = |left: &[Rule], right: &[Rule]| {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|r| right.iter().any(|s| s.annotation == r.annotation))
        };
        same(&self.rules, &other.rules)
            && self.targets.len() == other.targets.len()
            && self.targets.iter().all(|t| {
                other.targets.iter().any(|u| {
                    t.steps == u.steps && t.ty == u.ty && same(&t.constraints, &u.constraints)
                })
            })
    }
}

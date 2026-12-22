//! Track possible types without evaluating expressions or enumerating paths.
//! Each field access references earlier nodes, even for x = x.child. This
//! keeps a chain of conditional assignments from duplicating its prefixes.
use super::*;

enum Source {
    Bean(String),
    Attribute(Option<String>, Option<Scope>),
    Property(BTreeSet<usize>, Vec<String>),
}

#[derive(Default)]
pub(super) struct Receivers {
    sources: Vec<Source>,
    saved: scopes::Bindings<usize>,
    used: [BTreeSet<usize>; 2],
}

impl Receivers {
    pub(super) fn declare(&mut self, name: &str, scope: Scope, owner: &str) {
        let id = self.sources.len();
        self.sources.push(Source::Bean(owner.into()));
        self.saved.insert(Some(name), Some(scope), id);
    }

    fn lookup(&mut self, name: Option<&str>, scope: Option<Scope>) -> BTreeSet<usize> {
        let mut ids: BTreeSet<_> = self.saved.candidates(name, scope).collect();
        if scope != Some(Scope::Page) {
            ids.insert(self.sources.len());
            self.sources
                .push(Source::Attribute(name.map(str::to_owned), scope));
        }
        ids
    }

    fn collect(&mut self, value: &Value) -> BTreeSet<usize> {
        let (parents, keys) = match value {
            Value::Lookup(name) => return self.lookup(Some(name), None),
            Value::Member(name, key) => (self.lookup(Some(name), None), vec![key.clone()]),
            Value::ScopedMember(base, key) => (self.collect(base), vec![key.clone()]),
            Value::Index(base, key) => {
                if matches!(
                    key.as_ref(),
                    Value::Integer(_) | Value::Double(_) | Value::Null | Value::Boolean(_)
                ) {
                    return BTreeSet::new();
                }
                let mut names = Vec::new();
                let keys = if property_names(key, &mut names) {
                    names.into_iter().map(str::to_owned).collect()
                } else {
                    Vec::new()
                };
                (self.collect(base), keys)
            }
            Value::Select(_, yes, no) => {
                let mut ids = self.collect(yes);
                ids.extend(self.collect(no));
                return ids;
            }
            Value::Sequence(values) => {
                return values.last().map(|v| self.collect(v)).unwrap_or_default();
            }
            Value::Assign(_, rhs) => return self.collect(rhs),
            _ => {
                return scopes::attribute_key(value)
                    .map(|(name, scope)| self.lookup(name, Some(scope)))
                    .unwrap_or_default();
            }
        };
        if parents.is_empty() {
            return parents;
        }
        let id = self.sources.len();
        self.sources.push(Source::Property(parents, keys));
        BTreeSet::from([id])
    }

    pub(super) fn register(&mut self, base: &Value, write: bool) -> bool {
        let ids = self.collect(base);
        if ids.is_empty() {
            return false;
        }
        self.used[write as usize].extend(ids);
        true
    }

    pub(super) fn is_empty(&self) -> bool {
        self.used.iter().all(BTreeSet::is_empty)
    }

    pub(super) fn resolve(&self, beans: &Beans, dynamic: &mut [BTreeSet<String>; 2]) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        // Only expand computed names on paths actually used by a
        // dynamic property access. All parents precede their children.
        let mut needed = vec![false; self.sources.len()];
        for &id in self.used.iter().flatten() {
            needed[id] = true;
        }
        for (id, source) in self.sources.iter().enumerate().rev() {
            if needed[id]
                && let Source::Property(parents, _) = source
            {
                for &parent in parents {
                    needed[parent] = true;
                }
            }
        }
        let mut types: Vec<BTreeSet<String>> = Vec::new();
        for (source, needed) in self.sources.iter().zip(needed) {
            if !needed {
                types.push(BTreeSet::new());
                continue;
            }
            types.push(match source {
                Source::Attribute(name, scope) => beans.origins.attribute(name.as_deref(), *scope),
                Source::Bean(owner) => BTreeSet::from([owner.clone()]),
                Source::Property(ids, keys) => {
                    let owners = ids.iter().flat_map(|&i| types[i].iter().cloned()).collect();
                    beans.receiver_types(owners, keys)?
                }
            });
        }
        for (ids, targets) in self.used.iter().zip(dynamic) {
            for &id in ids {
                for owner in &types[id] {
                    targets.extend(beans.hierarchy(owner)?.into_iter().map(str::to_owned));
                }
            }
        }
        Ok(())
    }
}

impl Properties {
    pub(in super::super) fn remember(
        &mut self,
        name: Option<&str>,
        scope: Option<Scope>,
        value: &Value,
    ) {
        self.aliases.remember(name, scope, value);
        for id in self.receivers.collect(value) {
            self.receivers.saved.insert(name, scope, id);
        }
    }

    pub(in super::super) fn assignment(&mut self, target: &Value, value: &Value) {
        if let Value::Lookup(name) = target {
            self.remember(Some(name), None, value);
        } else if let Some((name, scope)) = scopes::attribute_key(target) {
            self.remember(name, Some(scope), value);
        }
    }
}

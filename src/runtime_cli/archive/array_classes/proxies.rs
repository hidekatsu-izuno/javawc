//! Canonical proxy classes, keyed by the defining loader and ordered interfaces.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    mem,
};

use unjw::wasm::dynamic_class::{
    MIRROR_ID, MIRROR_LOADER, PROXY_MIRROR_BASE, PROXY_NAMESPACE, SHARED_MIRROR_BASE,
};
use wasmtime::{
    AnyRef, AsContext, AsContextMut, Caller, Extern, Func, Global, Instance, Result, RootScope,
    Rooted, StructRef, Val, WeakGcRef, error::Context,
};

use super::Payload;

struct ProxyClass {
    // Specialized classes are kept separate even
    // while their runtime image is still being initialized.
    specialized: bool,
    site: Option<WeakGcRef>,
    mirror: WeakGcRef,
    loader: Option<WeakGcRef>,
    interfaces: Vec<WeakGcRef>,
    locals: HashMap<i32, i32>,
    runtime_image: Option<(Instance, Func)>,
    executables: Option<[Func; 2]>,
    fields: Option<Func>,
}

#[derive(Default)]
pub(super) struct ProxyClasses {
    classes: HashMap<i32, ProxyClass>,
    keys: HashMap<u64, Vec<i32>>,
    issued_classes: i32,
    issued_namespaces: i32,
    issued_runtime_names: usize,
}

impl ProxyClasses {
    pub(super) fn refresh<T>(&mut self, caller: &mut Caller<'_, T>) -> Result<()> {
        self.keys.clear();
        for (id, class) in mem::take(&mut self.classes) {
            if class.mirror.is_cleared() {
                continue;
            }
            let mut scope = RootScope::new(&mut *caller);
            let loader = match &class.loader {
                Some(loader) => {
                    let Some(loader) = loader.upgrade(&mut scope)? else {
                        continue;
                    };
                    Some(loader)
                }
                None => None,
            };
            let mut interfaces = Vec::with_capacity(class.interfaces.len());
            for interface in &class.interfaces {
                let Some(interface) = interface.upgrade(&mut scope)? else {
                    break;
                };
                interfaces.push(interface);
            }
            if interfaces.len() == class.interfaces.len() {
                self.keys
                    .entry(hash(&scope, loader, &interfaces)?)
                    .or_default()
                    .push(id);
                self.classes.insert(id, class);
            }
        }
        Ok(())
    }

    pub(super) fn intern<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        candidate: Rooted<StructRef>,
        loader: Option<Rooted<AnyRef>>,
        interfaces: &[Rooted<AnyRef>],
        local: i32,
        specialized: bool,
    ) -> Result<Rooted<StructRef>> {
        let namespace = self.ensure_namespace(caller)?;
        let hash = hash(&*caller, loader, interfaces)?;
        for id in self.keys.get(&hash).into_iter().flatten() {
            let entry = self.classes.get_mut(id).expect("registered proxy class");
            if !specialized
                && !entry.specialized
                && let Some(mirror) = entry.mirror.upgrade(&mut *caller)?
                && entry.matches(&mut *caller, loader, interfaces)?
            {
                entry.locals.insert(namespace, local);
                return mirror
                    .rooted_struct(&mut *caller)?
                    .context("invalid proxy class mirror");
            }
        }

        let id = PROXY_MIRROR_BASE + self.issued_classes;
        if id >= SHARED_MIRROR_BASE {
            return Err(wasmtime::format_err!("proxy class identifiers exhausted"));
        }
        let mirror = WeakGcRef::new(&mut *caller, candidate.to_anyref())?;
        let saved_loader = loader
            .map(|loader| WeakGcRef::new(&mut *caller, loader))
            .transpose()?;
        let interfaces = interfaces
            .iter()
            .map(|&interface| WeakGcRef::new(&mut *caller, interface))
            .collect::<Result<Vec<_>>>()?;
        candidate.set_payload_field(&mut *caller, MIRROR_ID as usize, Val::I32(id))?;
        candidate.set_payload_field(&mut *caller, MIRROR_LOADER as usize, Val::AnyRef(loader.map(Into::into)))?;
        self.issued_classes += 1;
        self.classes.insert(
            id,
            ProxyClass {
                specialized,
                site: None,
                mirror,
                loader: saved_loader,
                interfaces,
                locals: HashMap::from([(namespace, local)]),
                runtime_image: None,
                executables: None,
                fields: None,
            },
        );
        self.keys.entry(hash).or_default().push(id);
        Ok(candidate)
    }

    pub(super) fn register_executables(&mut self, id: i32, methods: Func, constructors: Func) {
        if let Some(class) = self.classes.get_mut(&id) {
            class.executables.get_or_insert([methods, constructors]);
        }
    }

    pub(super) fn register_fields(&mut self, id: i32, fields: Func) {
        if let Some(class) = self.classes.get_mut(&id) {
            class.fields.get_or_insert(fields);
        }
    }

    pub(super) fn declarations(&self, id: i32, kind: i32) -> Option<Func> {
        let class = self.classes.get(&id)?;
        match kind {
            0 | 1 => Some(class.executables?[kind as usize]),
            2 => class.fields,
            _ => None,
        }
    }

    pub(super) fn runtime_image<T>(
        &self,
        caller: &mut Caller<'_, T>,
        loader: Option<Rooted<AnyRef>>,
        interfaces: &[Rooted<AnyRef>],
        site: Option<Rooted<AnyRef>>,
    ) -> Result<Option<(Instance, Func)>> {
        let hash = hash(&*caller, loader, interfaces)?;
        for id in self.keys.get(&hash).into_iter().flatten() {
            let entry = &self.classes[id];
            if entry.specialized == site.is_some()
                && match (site, &entry.site) {
                    (None, None) => true,
                    (Some(actual), Some(saved)) => same(&mut *caller, actual, saved)?,
                    _ => false,
                }
                && !entry.mirror.is_cleared()
                && entry.matches(&mut *caller, loader, interfaces)?
            {
                return Ok(entry.runtime_image);
            }
        }
        Ok(None)
    }

    pub(super) fn remember_runtime_image(
        &mut self,
        id: i32,
        image: (Instance, Func),
        site: Option<WeakGcRef>,
    ) -> Result<(Instance, Func)> {
        let class = self
            .classes
            .get_mut(&id)
            .context("missing generated proxy class")?;
        class.site = site;
        Ok(*class.runtime_image.get_or_insert(image))
    }

    pub(super) fn runtime_ordinal(&mut self) -> Result<usize> {
        let ordinal = (PROXY_MIRROR_BASE as usize)
            .checked_add(self.issued_runtime_names)
            .context("proxy class names exhausted")?;
        self.issued_runtime_names += 1;
        Ok(ordinal)
    }

    pub(super) fn local_index<T>(&self, caller: &mut Caller<'_, T>, id: i32) -> i32 {
        let Some(global) = namespace_global(caller) else {
            return i32::MAX;
        };
        let Some(namespace) = global.get(caller).i32() else {
            return i32::MAX;
        };
        self.classes
            .get(&id)
            .and_then(|entry| entry.locals.get(&namespace))
            .copied()
            .unwrap_or(i32::MAX)
    }

    fn ensure_namespace<T>(&mut self, caller: &mut Caller<'_, T>) -> Result<i32> {
        let global = namespace_global(caller).context("missing proxy namespace global")?;
        let namespace = global
            .get(&mut *caller)
            .i32()
            .context("invalid proxy namespace global")?;
        if namespace != 0 {
            return Ok(namespace);
        }
        let namespace = self
            .issued_namespaces
            .checked_add(1)
            .context("proxy namespaces exhausted")?;
        global.set(caller, Val::I32(namespace))?;
        self.issued_namespaces = namespace;
        Ok(namespace)
    }
}

impl ProxyClass {
    fn matches(
        &self,
        mut store: impl AsContextMut,
        loader: Option<Rooted<AnyRef>>,
        interfaces: &[Rooted<AnyRef>],
    ) -> Result<bool> {
        let equivalent_loader = match (loader, &self.loader) {
            (None, None) => true,
            (Some(loader), Some(candidate)) => same(&mut store, loader, candidate)?,
            _ => false,
        };
        if !equivalent_loader || self.interfaces.len() != interfaces.len() {
            return Ok(false);
        }
        for (&interface, candidate) in interfaces.iter().zip(&self.interfaces) {
            if !same(&mut store, interface, candidate)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn namespace_global<T>(caller: &mut Caller<'_, T>) -> Option<Global> {
    caller
        .get_export(PROXY_NAMESPACE)
        .and_then(Extern::into_global)
}

fn same(
    mut store: impl AsContextMut,
    actual: Rooted<AnyRef>,
    candidate: &WeakGcRef,
) -> Result<bool> {
    let Some(candidate) = candidate.upgrade(&mut store)? else {
        return Ok(false);
    };
    Rooted::ref_eq(store, &actual, &candidate)
}

fn hash(
    store: impl AsContext,
    loader: Option<Rooted<AnyRef>>,
    interfaces: &[Rooted<AnyRef>],
) -> Result<u64> {
    let mut hash = DefaultHasher::new();
    hash.write_u8(u8::from(loader.is_some()));
    if let Some(loader) = loader {
        loader.ref_hash(store.as_context(), &mut hash)?;
    }
    for interface in interfaces {
        interface.ref_hash(store.as_context(), &mut hash)?;
    }
    Ok(hash.finish())
}

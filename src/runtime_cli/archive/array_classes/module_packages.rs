//! Records package definitions and the origin of named module descriptors.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::{collections::HashMap, mem};

use unjw::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{
    AnyRef, ArrayRef, ArrayRefPre, Caller, EqRef, Func, Linker, OwnedRooted, Result, RootScope,
    Rooted, StructRef, Val, WeakGcRef, error::Context,
};

use super::{Runtime, key, with_classes};
use crate::runtime_cli::archive::dynamic_classes::string_units;

type Names = HashMap<Vec<u16>, Package>;

struct Package {
    name: OwnedRooted<StructRef>,
    unnamed: bool,
}

struct Entry<T> {
    object: WeakGcRef,
    value: T,
}

#[derive(Default)]
pub(super) struct Packages {
    bootstrap: Names,
    loaders: HashMap<u64, Vec<Entry<Names>>>,
    descriptors: HashMap<u64, Vec<Entry<Func>>>,
}

fn refresh<T, V>(
    entries: &mut HashMap<u64, Vec<Entry<V>>>,
    caller: &mut Caller<'_, T>,
) -> Result<()> {
    for entry in mem::take(entries).into_values().flatten() {
        let mut scope = RootScope::new(&mut *caller);
        if let Some(object) = entry.object.upgrade(&mut scope)? {
            entries
                .entry(key(&scope, &object)?)
                .or_default()
                .push(entry);
        }
    }
    Ok(())
}

impl Packages {
    pub(super) fn refresh<T>(&mut self, caller: &mut Caller<'_, T>) -> Result<()> {
        refresh(&mut self.loaders, caller)?;
        refresh(&mut self.descriptors, caller)
    }
}

fn position<T, V>(
    entries: &[Entry<V>],
    caller: &mut Caller<'_, T>,
    object: Rooted<AnyRef>,
) -> Result<Option<usize>> {
    for (index, entry) in entries.iter().enumerate() {
        if let Some(candidate) = entry.object.upgrade(&mut *caller)?
            && Rooted::ref_eq(&*caller, &object, &candidate)?
        {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn register_package<T>(
    caller: &mut Caller<'_, T>,
    runtime: Runtime<T>,
    loader: Option<Rooted<AnyRef>>,
    name: Rooted<StructRef>,
    unnamed: bool,
) -> Result<()> {
    let units = string_units(caller, Val::AnyRef(Some(name.to_anyref().into())))?
        .context("missing package name")?;
    with_classes(caller, runtime, |classes, caller| {
        let packages = &mut classes.module_packages;
        let names = if let Some(loader) = loader {
            let entries = packages.loaders.entry(key(&*caller, &loader)?).or_default();
            let index = match position(entries, caller, loader)? {
                Some(index) => index,
                None => {
                    entries.push(Entry {
                        object: WeakGcRef::new(&mut *caller, loader)?,
                        value: Names::new(),
                    });
                    entries.len() - 1
                }
            };
            &mut entries[index].value
        } else {
            &mut packages.bootstrap
        };
        if let Some(package) = names.get_mut(&units) {
            package.unnamed |= unnamed;
        } else {
            names.insert(
                units,
                Package {
                    name: name.to_owned_rooted(caller)?,
                    unnamed,
                },
            );
        }
        Ok(())
    })
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: Runtime<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RegisterOriginModuleDescriptor.name(),
        move |mut caller: Caller<'_, T>, module: Rooted<StructRef>, source: Option<Func>| {
            let source = source.context("missing module descriptor callback")?;
            let module = module.to_anyref();
            with_classes(&mut caller, runtime, |classes, caller| {
                let entries = classes
                    .module_packages
                    .descriptors
                    .entry(key(&*caller, &module)?)
                    .or_default();
                if position(entries, caller, module)?.is_none() {
                    entries.push(Entry {
                        object: WeakGcRef::new(caller, module)?,
                        value: source,
                    });
                }
                Ok(())
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadOriginModuleDescriptor.name(),
        move |mut caller: Caller<'_, T>, module: Rooted<StructRef>| {
            let module = module.to_anyref();
            let source = with_classes(&mut caller, runtime, |classes, caller| {
                let entries = classes
                    .module_packages
                    .descriptors
                    .get(&key(&*caller, &module)?)
                    .map_or(&[][..], Vec::as_slice);
                Ok(position(entries, caller, module)?.map(|index| entries[index].value))
            })?;
            let Some(source) = source else {
                return Ok(None);
            };
            let descriptor = source
                .typed::<(), Option<Rooted<EqRef>>>(&caller)?
                .call(&mut caller, ())?
                .context("missing named module descriptor")?;
            Ok(Some(
                descriptor
                    .rooted_struct(&mut caller)?
                    .context("invalid named module descriptor")?,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegisterLoaderPackageName.name(),
        move |mut caller: Caller<'_, T>,
              loader: Option<Rooted<EqRef>>,
              name: Rooted<StructRef>,
              unnamed: i32| {
            register_package(
                &mut caller,
                runtime,
                loader.map(|loader| loader.to_anyref()),
                name,
                unnamed != 0,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadLoaderPackageNames.name(),
        move |mut caller: Caller<'_, T>,
              loader: Option<Rooted<EqRef>>,
              unnamed_only: i32,
              template: Rooted<ArrayRef>| {
            let values = with_classes(&mut caller, runtime, |classes, caller| {
                let packages = &classes.module_packages;
                let names = if let Some(loader) = loader.map(|loader| loader.to_anyref()) {
                    let entries = packages
                        .loaders
                        .get(&key(&*caller, &loader)?)
                        .map_or(&[][..], Vec::as_slice);
                    position(entries, caller, loader)?.map(|index| &entries[index].value)
                } else {
                    Some(&packages.bootstrap)
                };
                Ok(names
                    .into_iter()
                    .flat_map(Names::values)
                    .filter(|package| unnamed_only == 0 || package.unnamed)
                    .map(|package| {
                        Val::AnyRef(Some(package.name.to_rooted(&mut *caller).to_anyref().into()))
                    })
                    .collect::<Vec<_>>())
            })?;
            let array_type = template.ty(&caller)?;
            let allocation = ArrayRefPre::new(&mut caller, array_type);
            ArrayRef::new_fixed(&mut caller, &allocation, &values)
        },
    )?;
    Ok(())
}

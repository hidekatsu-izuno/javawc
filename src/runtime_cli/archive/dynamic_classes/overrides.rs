//! Final-method checks for classes prepared by a Java class loader.

use std::sync::Arc;

use javawc::wasm::dynamic_class::{CLASS_ID_BASE, Class, FinalMethodClass, LinkedFinalMethods};
use wasmtime::{ArrayRef, Caller, Linker, OwnedRooted, Result, Rooted, error::Context};

use super::{GuestArray, Object, Payload, Prepared, Token, char_array};
use javawc::wasm::archive_runtime::{Import, MODULE};

const LOADER_SCOPE: usize = 0;
const CLASS_ID: usize = 3;
const SUPERCLASS: usize = 11;
const DEFINING_LOADER: usize = 12;

pub(super) struct Metadata {
    array: OwnedRooted<ArrayRef>,
    methods: Arc<LinkedFinalMethods>,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut super::super::Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::VerifyDefinedOverrides.name(),
        move |mut caller: Caller<'_, T>,
              token: Token,
              loader: Object,
              superclass: Object,
              metadata: GuestArray,
              chars: GuestArray| {
            let prepared = token
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Prepared>())
                .context("invalid class definition")?;
            let class = Arc::clone(&prepared.class);
            if class.override_signatures().next().is_none() {
                return Ok(None);
            }
            let linked = linked_methods(&mut caller, state, &metadata)?;
            let supers = superclasses(&mut caller, state, &linked, &loader, superclass)?;
            let package = package(class.name());
            for (name, descriptor) in class.override_signatures() {
                for (owner, same_loader) in &supers {
                    if let Some(package_only) = owner.final_method(name, descriptor)
                        && (!package_only || *same_loader && package == self::package(owner.name()))
                    {
                        let child = class.name().replace('/', ".");
                        let method = if class.release() == 8 {
                            format!("{name}.{descriptor}")
                        } else {
                            let owner = owner.name().replace('/', ".");
                            format!("{owner}.{name}{descriptor}")
                        };
                        let message = format!("class {child} overrides final method {method}");
                        return Ok(Some(char_array(
                            &mut caller,
                            &chars,
                            message.encode_utf16(),
                        )?));
                    }
                }
            }
            Ok(None)
        },
    )?;
    Ok(())
}

fn package(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(package, _)| package)
}

enum Superclass<'a> {
    Linked(&'a FinalMethodClass),
    Defined(Arc<Class>),
}

impl Superclass<'_> {
    fn name(&self) -> &str {
        match self {
            Self::Linked(owner) => &owner.name,
            Self::Defined(owner) => owner.name(),
        }
    }

    fn final_method(&self, name: &str, descriptor: &str) -> Option<bool> {
        match self {
            Self::Linked(owner) => owner.methods.iter().find_map(|(method, desc, package)| {
                (method == name && desc == descriptor).then_some(*package)
            }),
            Self::Defined(owner) => owner.final_method_requires_package(name, descriptor),
        }
    }
}

fn superclasses<'a, T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut super::super::Runtime,
    linked: &'a LinkedFinalMethods,
    loader: &Object,
    direct: Object,
) -> Result<Vec<(Superclass<'a>, bool)>> {
    let loader_scope = loader
        .payload_field(&mut *caller, LOADER_SCOPE)?
        .unwrap_i32();
    let mut ancestors = Vec::new();
    let mut superclass = Some(direct);
    while let Some(mirror) = superclass {
        let id = mirror.payload_field(&mut *caller, CLASS_ID)?.unwrap_i32();
        let owner = if id >= CLASS_ID_BASE {
            let classes = &state(caller.data_mut()).defined_classes.classes;
            let class = &classes
                .get(&id)
                .context("runtime-defined superclass is missing")?
                .class;
            Some(Superclass::Defined(Arc::clone(class)))
        } else {
            linked.get(&id).map(Superclass::Linked)
        };
        if let Some(owner) = owner {
            let defining = mirror.payload_field(&mut *caller, DEFINING_LOADER)?;
            let same_loader = if let Some(defining) = defining.anyref().flatten() {
                Rooted::ref_eq(&*caller, defining, &loader.to_anyref())?
            } else {
                // Linked mirrors carry their canonical archive loader scope in place
                // of a direct reference. Scope zero denotes the bootstrap loader.
                let scope = mirror
                    .payload_field(&mut *caller, LOADER_SCOPE)?
                    .unwrap_i32();
                scope != 0 && scope == loader_scope
            };
            ancestors.push((owner, same_loader));
        }
        superclass = mirror
            .payload_field(&mut *caller, SUPERCLASS)?
            .anyref()
            .flatten()
            .map(|parent| {
                parent
                    .as_struct(&*caller)
                    .and_then(|class| class.context("invalid superclass"))
            })
            .transpose()?;
    }
    Ok(ancestors)
}

fn linked_methods<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut super::super::Runtime,
    metadata: &GuestArray,
) -> Result<Arc<LinkedFinalMethods>> {
    let tables = std::mem::take(&mut state(caller.data_mut()).defined_classes.final_methods);
    let previous = (|| -> Result<Option<Arc<LinkedFinalMethods>>> {
        for table in &tables {
            if Rooted::ref_eq(&*caller, &table.array, metadata)? {
                return Ok(Some(Arc::clone(&table.methods)));
            }
        }
        Ok(None)
    })();
    state(caller.data_mut()).defined_classes.final_methods = tables;
    if let Some(methods) = previous? {
        return Ok(methods);
    }
    let bytes = metadata
        .elems(&mut *caller)?
        .map(|byte| byte.unwrap_i32() as u8)
        .collect::<Vec<_>>();
    let methods = Arc::new(serde_json::from_slice(&bytes).context("invalid linked final methods")?);
    let array = metadata.to_owned_rooted(&mut *caller)?;
    state(caller.data_mut())
        .defined_classes
        .final_methods
        .push(Metadata {
            array,
            methods: Arc::clone(&methods),
        });
    Ok(methods)
}

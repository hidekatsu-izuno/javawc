//! Runtime grants are scoped to a store and retain neither application loaders
//! nor service classes. They never alter the archived ModuleDescriptor.
use super::*;
use unjw::wasm::archive_runtime::module_access::{ILLEGAL_CALLER, UNKNOWN_PACKAGE, Update};

pub(super) struct Grant {
    owner: ModuleKey,
    target: ModuleKey,
    package: Option<String>,
    open: bool,
}

pub(super) struct Service {
    owner: ModuleKey,
    class: WeakGcRef,
}

impl ProxyModules {
    pub(super) fn permits<T>(
        &self,
        caller: &mut Caller<'_, T>,
        owner: &Module,
        target: &Module,
        package: Option<&str>,
        open: bool,
    ) -> Result<bool> {
        for grant in &self.grants {
            if (!open || grant.open)
                && grant.package.as_deref() == package
                && grant.owner.matches(caller, owner)?
                && grant.target.matches(caller, target)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn uses<T>(&self, caller: &mut Caller<'_, T>, owner: &Module, class: Object) -> Result<bool> {
        for entry in &self.services {
            if entry.owner.matches(caller, owner)?
                && let Some(saved) = entry.class.upgrade(&mut *caller)?
                && Rooted::ref_eq(&*caller, &saved, &class.to_anyref())?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ModuleUsesClass.name(),
        move |mut caller: Caller<'_, T>, owner: Object, class: Object| -> Result<i32> {
            let owner = Module::read(&mut caller, owner)?;
            let Some(name) = &owner.name else {
                return Ok(1);
            };
            let service =
                text(&mut caller, class, MIRROR_NAME as usize)?.context("missing service name")?;
            let classes = &state(caller.data_mut()).defined_classes.archive_classes;
            if classes
                .module_uses
                .get(name)
                .is_some_and(|uses| uses.automatic || uses.services.contains(&service))
            {
                return Ok(1);
            }
            Ok(i32::from(with_modules(
                &mut caller,
                state,
                |modules, caller| modules.uses(caller, &owner, class),
            )?))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::UpdateModule.name(),
        move |mut caller: Caller<'_, T>,
              source: Object,
              actor: Option<Object>,
              arg: Object,
              other: Option<Object>,
              op: i32|
              -> Result<i32> {
            let owner = Module::read(&mut caller, source)?;
            let Some(name) = &owner.name else {
                return Ok(0);
            };
            let use_service = op == Update::Use as i32;
            let open = op == Update::Open as i32;
            let package = open || op == Update::Export as i32;
            if !package && !use_service && op != Update::Read as i32 {
                wasmtime::bail!("invalid module operation");
            }
            if use_service
                && state(caller.data_mut())
                    .defined_classes
                    .archive_classes
                    .module_uses
                    .get(name)
                    .is_some_and(|uses| uses.automatic)
            {
                return Ok(0);
            }
            let Some(actor) = actor else {
                return Ok(ILLEGAL_CALLER);
            };
            let actor_module = Module::read(&mut caller, actor)?;
            if !owner.same(&caller, &actor_module)?
                && !(open
                    && package_access(&mut caller, state, source, Some(actor), arg, true)?
                        == Some(true))
            {
                return Ok(ILLEGAL_CALLER);
            }
            if use_service {
                return with_modules(&mut caller, state, |modules, caller| {
                    if !modules.uses(caller, &owner, arg)? {
                        modules.services.push(Service {
                            owner: ModuleKey::new(caller, owner)?,
                            class: WeakGcRef::new(caller, arg.to_anyref())?,
                        });
                    }
                    Ok(0)
                });
            }
            let (package, target) = if package {
                let units = string_units(&mut caller, Val::AnyRef(Some(arg.to_anyref().into())))?
                    .context("missing package name")?;
                let package = String::from_utf16_lossy(&units);
                let archives = &state(caller.data_mut()).defined_classes.archive_classes;
                if !archives
                    .module_access
                    .get(name)
                    .is_some_and(|packages| packages.contains_key(&package))
                {
                    return Ok(UNKNOWN_PACKAGE);
                }
                (Some(package), other.context("missing target module")?)
            } else {
                (None, arg)
            };
            let target = Module::read(&mut caller, target)?;
            with_modules(&mut caller, state, |modules, caller| {
                if !modules.permits(caller, &owner, &target, package.as_deref(), open)? {
                    modules.grants.push(Grant {
                        owner: ModuleKey::new(caller, owner)?,
                        target: ModuleKey::new(caller, target)?,
                        package,
                        open,
                    });
                }
                Ok(0)
            })
        },
    )?;
    Ok(())
}

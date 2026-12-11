//! The initiating loaders and loader constraints for each JVM binary name.

use std::collections::HashMap;

use javawc::wasm::{archive_runtime::MODULE, dynamic_class::descriptor_classes};
use wasmtime::{AnyRef, Caller, Linker, Result, Rooted, WeakGcRef};

use super::{super::Runtime, GuestArray, Import, Object, linkage, units};

#[derive(Clone)]
struct Initiator {
    loader: WeakGcRef,
    class: Option<WeakGcRef>,
}

#[derive(Clone, Default)]
struct NameConstraints {
    groups: Vec<Vec<Initiator>>,
}

impl NameConstraints {
    fn prune(&mut self) {
        self.groups.retain_mut(|group| {
            group.retain(|entry| !entry.loader.is_cleared());
            !group.is_empty()
        });
    }

    fn locate<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        loader: &Rooted<AnyRef>,
    ) -> Result<Option<(usize, usize)>> {
        self.prune();
        for (group, members) in self.groups.iter().enumerate() {
            for (index, entry) in members.iter().enumerate() {
                if let Some(candidate) = entry.loader.upgrade(&mut *caller)?
                    && Rooted::ref_eq(&*caller, loader, &candidate)?
                {
                    return Ok(Some((group, index)));
                }
            }
        }
        Ok(None)
    }

    fn loaded<T>(
        &self,
        caller: &mut Caller<'_, T>,
        group: usize,
    ) -> Result<Option<Rooted<AnyRef>>> {
        for entry in &self.groups[group] {
            if let Some(class) = &entry.class
                && let Some(class) = class.upgrade(&mut *caller)?
            {
                return Ok(Some(class));
            }
        }
        Ok(None)
    }

    fn register<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        loader: Rooted<AnyRef>,
        class: Rooted<AnyRef>,
    ) -> Result<bool> {
        if let Some((group, member)) = self.locate(caller, &loader)? {
            if let Some(previous) = self.loaded(caller, group)? {
                if !Rooted::ref_eq(&*caller, &class, &previous)? {
                    return Ok(false);
                }
                if self.groups[group][member]
                    .class
                    .as_ref()
                    .is_some_and(|class| !class.is_cleared())
                {
                    return Ok(true);
                }
            }
            self.groups[group][member].class = Some(WeakGcRef::new(caller, class)?);
        } else {
            self.groups.push(vec![Initiator {
                loader: WeakGcRef::new(&mut *caller, loader)?,
                class: Some(WeakGcRef::new(caller, class)?),
            }]);
        }
        Ok(true)
    }

    fn compatible<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        left: &Rooted<AnyRef>,
        right: &Rooted<AnyRef>,
    ) -> Result<bool> {
        if let (Some((left, _)), Some((right, _))) =
            (self.locate(caller, left)?, self.locate(caller, right)?)
            && left != right
            && let (Some(left), Some(right)) =
                (self.loaded(caller, left)?, self.loaded(caller, right)?)
        {
            return Rooted::ref_eq(&*caller, &left, &right);
        }
        Ok(true)
    }

    fn constrain<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        left: Rooted<AnyRef>,
        right: Rooted<AnyRef>,
    ) -> Result<()> {
        let left_entry = self.locate(caller, &left)?;
        let right_entry = self.locate(caller, &right)?;
        let mut participant = |loader| -> Result<Initiator> {
            Ok(Initiator {
                loader: WeakGcRef::new(&mut *caller, loader)?,
                class: None,
            })
        };
        match (left_entry, right_entry) {
            (Some((left, _)), Some((right, _))) if left != right => {
                let high = left.max(right);
                let low = left.min(right);
                let other = self.groups.swap_remove(high);
                self.groups[low].extend(other);
            }
            (Some((group, _)), None) => self.groups[group].push(participant(right)?),
            (None, Some((group, _))) => self.groups[group].push(participant(left)?),
            (None, None) => self
                .groups
                .push(vec![participant(left)?, participant(right)?]),
            _ => {}
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct LoadingConstraints {
    names: HashMap<String, NameConstraints>,
}

impl LoadingConstraints {
    pub(super) fn prune(&mut self) {
        self.names.retain(|_, constraints| {
            constraints.prune();
            !constraints.groups.is_empty()
        });
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RecordLoaderInitiation.name(),
        move |mut caller: Caller<'_, T>, loader: Object, class: Object, name: GuestArray| {
            let name = String::from_utf16_lossy(&units(&mut caller, &name)?);
            if name.starts_with('[') {
                return Ok(0);
            }
            with_constraints(&mut caller, state, |constraints, caller| {
                constraints
                    .names
                    .entry(name)
                    .or_default()
                    .register(caller, loader.to_anyref(), class.to_anyref())
                    .map(|allowed| i32::from(!allowed))
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ImposeLoadingConstraint.name(),
        move |mut caller: Caller<'_, T>, left: i32, right: i32, descriptor: GuestArray| {
            let left = linkage::loader_for(&mut caller, state, left)?;
            let right = linkage::loader_for(&mut caller, state, right)?;
            let descriptor = String::from_utf16_lossy(&units(&mut caller, &descriptor)?);
            impose(&mut caller, state, [(left, right, descriptor.as_str())])
                .map(|failure| i32::from(failure.is_some()))
        },
    )?;
    Ok(())
}

pub(super) fn impose<'a, T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    requirements: impl IntoIterator<Item = (Rooted<AnyRef>, Rooted<AnyRef>, &'a str)>,
) -> Result<Option<String>> {
    with_constraints(caller, state, |constraints, caller| {
        // Stage the touched names so an unsuccessful preparation cannot
        // change bindings for classes that linked successfully before it.
        let mut staged = HashMap::<String, NameConstraints>::new();
        for (left, right, descriptor) in requirements {
            if Rooted::ref_eq(&*caller, &left, &right)? {
                continue;
            }
            for name in descriptor_classes(descriptor) {
                let name = name.replace('/', ".");
                let group = staged
                    .entry(name.clone())
                    .or_insert_with(|| constraints.names.get(&name).cloned().unwrap_or_default());
                if !group.compatible(caller, &left, &right)? {
                    return Ok(Some(name));
                }
                group.constrain(caller, left, right)?;
            }
        }
        constraints.names.extend(staged);
        Ok(None)
    })
}

fn with_constraints<T, R>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    operation: impl FnOnce(&mut LoadingConstraints, &mut Caller<'_, T>) -> Result<R>,
) -> Result<R> {
    let mut constraints = std::mem::take(&mut state(caller.data_mut()).defined_classes.constraints);
    let result = operation(&mut constraints, caller);
    state(caller.data_mut()).defined_classes.constraints = constraints;
    result
}

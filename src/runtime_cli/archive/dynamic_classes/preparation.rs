//! Verification and loading constraints before a class can be used.

use std::collections::{BTreeSet, HashMap, HashSet};

use javawc::wasm::{
    archive_runtime::MODULE,
    dynamic_class::{INTERFACE_ACCESS, THROW_VERIFY_ERROR, VirtualMethod, descriptor_classes},
};
use wasmtime::{
    AsContextMut, Caller, ExnRef, Extern, Linker, OwnedRooted, Result, Val, error::Context,
};

use super::{super::Runtime, Definition, GuestArray, Import, char_array, constraints, linkage};

#[derive(Clone, Default)]
pub(super) enum Preparation {
    #[default]
    Pending,
    Verifying,
    Ready,
    Failed(Failure),
}

#[derive(Clone)]
pub(super) enum Failure {
    LoaderConstraint(String),
    Verification(OwnedRooted<ExnRef>),
    InvalidBytecode(String),
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::EnsureClassPrepared.name(),
        move |mut caller: Caller<'_, T>, id: i32, chars: GuestArray| match ensure(
            &mut caller,
            state,
            id,
        )? {
            None => Ok(None),
            Some(Failure::LoaderConstraint(message)) => {
                char_array(&mut caller, &chars, message.encode_utf16()).map(Some)
            }
            Some(Failure::Verification(exception)) => {
                let exception = exception.to_rooted(&mut caller);
                caller.as_context_mut().throw(exception)
            }
            Some(Failure::InvalidBytecode(message)) => {
                let message = char_array(&mut caller, &chars, message.encode_utf16())?;
                if let Some(throw) = caller
                    .get_export(THROW_VERIFY_ERROR)
                    .and_then(Extern::into_func)
                {
                    throw.call(
                        &mut caller,
                        &[Val::AnyRef(Some(message.to_anyref()))],
                        &mut [],
                    )?;
                }
                // Older Wasm artifacts use the linkage error returned through this import.
                Ok(Some(message))
            }
        },
    )?;
    Ok(())
}

fn ensure<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    id: i32,
) -> Result<Option<Failure>> {
    let definitions = &state(caller.data_mut()).defined_classes.classes;
    let root = definitions.get(&id).context("unknown class to prepare")?;
    if matches!(root.preparation, Preparation::Pending) {
        let mut pending = vec![(id, 0)];
        while let Some((class, next)) = pending.pop() {
            let definitions = &state(caller.data_mut()).defined_classes.classes;
            let preparation = if let Some(&parent) = definitions[&class].dependencies.get(next) {
                match &definitions[&parent].preparation {
                    Preparation::Pending => {
                        pending.push((class, next));
                        pending.push((parent, 0));
                        continue;
                    }
                    Preparation::Ready | Preparation::Verifying => {
                        pending.push((class, next + 1));
                        continue;
                    }
                    Preparation::Failed(failure) => Preparation::Failed(failure.clone()),
                }
            } else {
                set_preparation(caller, state, class, Preparation::Verifying);
                match prepare(caller, state, class) {
                    Ok(preparation) => preparation,
                    Err(error) => {
                        set_preparation(caller, state, class, Preparation::Pending);
                        return Err(error);
                    }
                }
            };
            set_preparation(caller, state, class, preparation);
        }
    }
    Ok(
        match &state(caller.data_mut()).defined_classes.classes[&id].preparation {
            Preparation::Failed(failure) => Some(failure.clone()),
            Preparation::Ready | Preparation::Verifying => None,
            Preparation::Pending => unreachable!("pending class preparation"),
        },
    )
}

fn set_preparation<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    id: i32,
    preparation: Preparation,
) {
    state(caller.data_mut())
        .defined_classes
        .classes
        .get_mut(&id)
        .expect("preparing class")
        .preparation = preparation;
}

fn prepare<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    id: i32,
) -> Result<Preparation> {
    let class = state(caller.data_mut()).defined_classes.classes[&id]
        .class
        .clone();
    if let Some(exception) = linkage::verify_handlers(caller, state, id, &class)? {
        return Ok(Preparation::Failed(Failure::Verification(exception)));
    }
    if let Some(failure) = linkage::verify_code(caller, state, id, &class)? {
        return Ok(Preparation::Failed(failure));
    }
    let requirements = requirements(&state(caller.data_mut()).defined_classes.classes, id);
    if requirements.is_empty() {
        return Ok(Preparation::Ready);
    }
    let mut loaders = HashMap::new();
    for &(left, right, _) in &requirements {
        for owner in [left, right] {
            if let std::collections::hash_map::Entry::Vacant(entry) = loaders.entry(owner) {
                entry.insert(linkage::loader_for(caller, state, owner)?);
            }
        }
    }
    let failure = constraints::impose(
        caller,
        state,
        requirements
            .iter()
            .map(|(left, right, descriptor)| (loaders[left], loaders[right], descriptor.as_str())),
    )?;
    Ok(if let Some(name) = failure {
        let class_name = state(caller.data_mut()).defined_classes.classes[&id]
            .class
            .name();
        Preparation::Failed(Failure::LoaderConstraint(format!(
            "loader constraint violation preparing {} for {name}",
            class_name.replace('/', ".")
        )))
    } else {
        Preparation::Ready
    })
}

fn requirements(definitions: &HashMap<i32, Definition>, id: i32) -> BTreeSet<(i32, i32, String)> {
    let owner = &definitions[&id];
    let ancestors = ancestors(definitions, id);
    let interfaces: Vec<_> = ancestors
        .iter()
        .copied()
        .filter(|id| is_interface(&definitions[id]))
        .collect();
    let declared: HashSet<_> = owner
        .class
        .virtual_methods()
        .map(|method| (method.name, method.descriptor))
        .collect();
    let mut result = BTreeSet::new();
    for parent in ancestors {
        for method in definitions[&parent].class.virtual_methods() {
            // Package-private overriding requires the same defining loader.
            // That equality, and any transitively inherited constraint, is
            // already represented by the loaders on the visible declarations.
            if method.visible_across_packages()
                && declared.contains(&(method.name, method.descriptor))
            {
                require(&mut result, id, parent, method.descriptor);
            }
        }
    }
    for &interface in &interfaces {
        for method in definitions[&interface].class.virtual_methods() {
            if !declared.contains(&(method.name, method.descriptor))
                && let Some(selected) = select_inherited(definitions, id, &interfaces, method)
            {
                require(&mut result, selected, interface, method.descriptor);
            }
        }
    }
    result
}

fn require(results: &mut BTreeSet<(i32, i32, String)>, left: i32, right: i32, descriptor: &str) {
    if left != right && descriptor_classes(descriptor).any(|name| !name.starts_with("java/")) {
        results.insert((left.min(right), left.max(right), descriptor.into()));
    }
}

fn is_interface(definition: &Definition) -> bool {
    definition.class.access() & INTERFACE_ACCESS != 0
}

fn ancestors(definitions: &HashMap<i32, Definition>, id: i32) -> Vec<i32> {
    let mut pending = definitions[&id].dependencies.clone();
    let mut visited = HashSet::new();
    let mut result = Vec::new();
    while let Some(id) = pending.pop() {
        if visited.insert(id) {
            result.push(id);
            pending.extend(&definitions[&id].dependencies);
        }
    }
    result
}

fn select_inherited(
    definitions: &HashMap<i32, Definition>,
    class: i32,
    interfaces: &[i32],
    target: VirtualMethod<'_>,
) -> Option<i32> {
    let candidate = |id: i32| {
        definitions[&id]
            .class
            .virtual_methods()
            .find(|method| method.name == target.name && method.descriptor == target.descriptor)
    };
    let mut parent = Some(class);
    while let Some(id) = parent {
        if candidate(id).is_some() {
            return Some(id);
        }
        parent = definitions[&id]
            .dependencies
            .iter()
            .copied()
            .find(|id| !is_interface(&definitions[id]));
    }
    let candidates: Vec<_> = interfaces
        .iter()
        .filter_map(|&id| candidate(id).map(|method| (id, method)))
        .collect();
    let mut defaults = candidates.iter().filter(|(owner, method)| {
        !method.is_abstract()
            && !candidates
                .iter()
                .any(|(other, _)| other != owner && ancestors(definitions, *other).contains(owner))
    });
    let (selected, _) = defaults.next()?;
    defaults.next().is_none().then_some(*selected)
}

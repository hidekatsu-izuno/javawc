//! Allocation and constructor invocation for late-linked Java classes.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::sync::Arc;

use unjw::wasm::{
    archive_runtime::Import,
    dynamic_class::{
        self, CONSTRUCTOR_ACCESS, CONSTRUCTOR_LOADER_CONSTRAINT,
        INACCESSIBLE_CONSTRUCTOR, INITIALIZER, MISSING_CONSTRUCTOR, OBJECT_ALLOCATOR,
    },
};
use wasmtime::{
    Caller, ExternType, Func, Instance, Linker, Result, StoreContextMut, Val,
    error::Context,
};

use super::{
    super::{Runtime, WasiAccess, array_classes},
    MODULE, Object, compiled_image, constraints, linkage,
};

#[derive(Clone, Copy)]
pub(super) enum Resolution {
    Linked(Instance, Func),
    Failed(i32),
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::AllocateResolvedObject.name(),
        move |mut caller: Caller<'_, T>, class: Object| -> Result<Object> {
            let id = linkage::linkage_id(&mut caller, state, class)?
                .context("missing allocation class")?;
            let (image, _) = compiled_image(&mut caller, state, wasi, id)
                .map_err(|error| wasmtime::format_err!("{error:#}"))?;
            let initialize = image
                .get_func(&mut caller, INITIALIZER)
                .context("missing allocation class initializer")?;
            array_classes::call(&mut caller, state, image, initialize, &[], &mut [])?;
            let allocate = image
                .get_func(&mut caller, OBJECT_ALLOCATOR)
                .context("missing object allocator")?;
            let mut result = [Val::AnyRef(None)];
            array_classes::call(&mut caller, state, image, allocate, &[], &mut result)?;
            object(&mut caller, &result[0])
        },
    )?;
    Ok(())
}

pub(super) fn bind<'m, T: 'static>(
    mut store: StoreContextMut<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    linker: &mut Linker<T>,
    imports: impl Iterator<Item = wasmtime::ImportType<'m>>,
) -> Result<()> {
    for import in imports {
        if linker.try_get_by_import(&mut store, &import)?.is_some() {
            continue;
        }
        let ExternType::Func(ty) = import.ty() else {
            return Err(wasmtime::format_err!("invalid constructor dispatch import"));
        };
        let descriptor = import.name().to_owned();
        let export = dynamic_class::constructor_export(&descriptor);
        let body = Func::new(&mut store, ty, move |mut caller, args, results| {
            let (index, args) = args
                .split_last()
                .context("missing constructor constant index")?;
            let index = u16::try_from(index.unwrap_i32())
                .ok()
                .filter(|&index| index != 0)
                .context("invalid constructor constant index")?;
            let (source, args) = args.split_last().context("missing constructor caller")?;
            let source = object(&mut caller, source)?;
            let owner = linkage::linkage_id(&mut caller, state, source)?
                .context("missing constructor caller class")?;
            let cached = state(caller.data_mut()).defined_classes.classes[&owner]
                .constructor_resolutions
                .get(&index)
                .copied();
            let resolution = if let Some(cached) = cached {
                cached
            } else {
                let receiver = args.first().context("missing constructor receiver")?;
                let binding = resolve(
                    &mut caller,
                    state,
                    wasi,
                    (source, owner),
                    receiver,
                    &descriptor,
                    &export,
                )?;
                *state(caller.data_mut())
                    .defined_classes
                    .classes
                    .get_mut(&owner)
                    .context("missing constructor constant owner")?
                    .constructor_resolutions
                    .entry(index)
                    .or_insert(binding)
            };
            let status = match resolution {
                Resolution::Linked(image, method) => {
                    array_classes::call(&mut caller, state, image, method, args, &mut [])?;
                    0
                }
                Resolution::Failed(status) => status,
            };
            results[0] = Val::I32(status);
            Ok(())
        });
        linker.define(&store, import.module(), import.name(), body)?;
    }
    Ok(())
}

fn resolve<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    (source, owner): (Object, i32),
    receiver: &Val,
    descriptor: &str,
    export: &str,
) -> Result<Resolution> {
    let instance = object(caller, receiver)?;
    let class = array_classes::defined_object_class(caller, state, instance)?
        .context("missing constructor receiver class")?;
    let id =
        linkage::linkage_id(caller, state, class)?.context("missing constructor class identity")?;
    let definition = state(caller.data_mut())
        .defined_classes
        .classes
        .get(&id)
        .map(|definition| Arc::clone(&definition.class))
        .context("missing constructor class")?;
    let Some(method) = definition
        .methods()
        .find(|method| method.is_constructor() && method.descriptor == descriptor)
    else {
        return Ok(Resolution::Failed(MISSING_CONSTRUCTOR));
    };
    let access = caller
        .get_export(CONSTRUCTOR_ACCESS)
        .and_then(|export| export.into_func())
        .context("missing constructor access check")?;
    let flags = definition.reflected_method_flags(method.access);
    let mut results = [Val::I32(0)];
    access.call(
        &mut *caller,
        &[
            Val::AnyRef(Some(source.to_anyref().into())),
            Val::AnyRef(Some(class.to_anyref().into())),
            Val::I32(flags),
            *receiver,
        ],
        &mut results,
    )?;
    if results[0].unwrap_i32() == 0 {
        return Ok(Resolution::Failed(INACCESSIBLE_CONSTRUCTOR));
    }
    if dynamic_class::descriptor_classes(descriptor).any(|name| !name.starts_with("java/")) {
        let from = linkage::loader_for(caller, state, owner)?;
        let to = linkage::loader_for(caller, state, id)?;
        if constraints::impose(caller, state, [(from, to, descriptor)])?.is_some() {
            return Ok(Resolution::Failed(CONSTRUCTOR_LOADER_CONSTRAINT));
        }
    }
    let (image, _) = compiled_image(caller, state, wasi, id)
        .map_err(|error| wasmtime::format_err!("{error:#}"))?;
    let method = image
        .get_func(caller, export)
        .context("missing resolved constructor body")?;
    Ok(Resolution::Linked(image, method))
}

fn object<T>(caller: &mut Caller<'_, T>, value: &Val) -> Result<Object> {
    value
        .unwrap_anyref()
        .context("missing object reference")?
        .rooted_struct(caller)?
        .context("invalid object reference")
}

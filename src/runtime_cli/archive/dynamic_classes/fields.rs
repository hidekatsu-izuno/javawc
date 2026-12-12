//! Discover fields by declaring class and access the compiled class's storage.

pub(super) mod bytecode;

use javawc::wasm::{
    archive_runtime::{
        MODULE,
        method_metadata::{Owner as ReflectionOwner, Query},
        module_access,
    },
    dynamic_class::{self, ReflectionMetadata},
};
use wasmtime::{Caller, Func, Instance, Linker, Rooted, TypedFunc, Val, error::Context};

use super::{
    super::{Runtime, WasiAccess},
    GuestArray, Import, Object, Payload, Result, array, char_array, compiled_image, encoded_type,
    instantiate_image, linkage,
    public_methods::{ReadReference, Reference, elements, read_array, structure},
    reflection_image, string_units, units,
};

pub(super) fn slot(id: i32) -> usize {
    id.wrapping_sub(i32::MIN) as u32 as usize
}

pub(super) fn register(
    fields: &mut Vec<Option<(i32, usize)>>,
    class: i32,
    count: usize,
) -> Result<Vec<i32>> {
    let first = fields.len();
    let end = first
        .checked_add(count)
        .filter(|&end| end <= slot(dynamic_class::FIELD_ID_LIMIT))
        .context("runtime-defined Java field identifiers exhausted")?;
    fields.extend((0..count).map(|index| Some((class, index))));
    Ok((first..end).map(|slot| i32::MIN + slot as i32).collect())
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CheckModulePackageAccess.name(),
        move |mut caller: Caller<'_, T>,
              owner: Object,
              accessor: Object,
              package: Object,
              open: i32| {
            if let Some(allowed) = super::proxy_modules::package_access(
                &mut caller,
                state,
                owner,
                Some(accessor),
                package,
                open != 0,
            )? {
                return Ok(i32::from(allowed));
            }
            let name = owner.payload_field(&mut caller, module_access::MODULE_NAME)?;
            let Some(name) = string_units(&mut caller, name)? else {
                return Ok(1);
            };
            let accessor = accessor.payload_field(&mut caller, module_access::MODULE_NAME)?;
            let accessor =
                string_units(&mut caller, accessor)?.map(|name| String::from_utf16_lossy(&name));
            let package = string_units(&mut caller, Val::AnyRef(Some(package.to_anyref())))?
                .context("missing module package name")?;
            let name = String::from_utf16_lossy(&name);
            let package = String::from_utf16_lossy(&package);
            let catalogue = &state(caller.data_mut())
                .defined_classes
                .archive_classes
                .module_access;
            let allowed = catalogue
                .get(&name)
                .and_then(|packages| packages.get(&package))
                .is_some_and(|access| {
                    let targets = if open == 0 {
                        &access.exports
                    } else {
                        &access.opens
                    };
                    targets.allows(accessor.as_deref())
                });
            Ok(i32::from(allowed))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadDefinedFields.name(),
        move |mut caller: Caller<'_, T>,
              id: i32,
              public: i32,
              flags: GuestArray,
              refs: GuestArray,
              chars: GuestArray| {
            let definition = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .context("unknown class for field reflection")?;
            let class = definition.class.clone();
            let ids = definition.field_ids.clone();
            let mut metadata = Vec::new();
            let mut types = Vec::new();
            for ((name, descriptor, access), id) in class.fields().zip(ids) {
                if public != 0 && access & dynamic_class::PUBLIC_ACCESS == 0 {
                    continue;
                }
                metadata.extend([Val::I32(id), Val::I32(class.reflected_method_flags(access))]);
                let name = char_array(&mut caller, &chars, name.encode_utf16())?;
                types.push(Val::AnyRef(Some(name.into())));
                types.push(encoded_type(&mut caller, &chars, descriptor)?);
            }
            Ok((
                array(&mut caller, &flags, &metadata)?,
                array(&mut caller, &refs, &types)?,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadDefinedFieldMetadata.name(),
        move |mut caller: Caller<'_, T>, id: i32, query: i32, operand: Reference| {
            let query = Query::from_id(query).context("unknown field reflection query")?;
            read_metadata(&mut caller, state, wasi, id, query, operand)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::QueryDefinedFields.name(),
        |mut caller: Caller<'_, T>,
         owner: Object,
         name: Option<GuestArray>,
         public: i32,
         template: GuestArray,
         declared: Option<Func>,
         superclass: Option<Func>,
         interfaces: Option<Func>,
         field_name: Option<Func>| {
            let callbacks = Callbacks {
                declared: declared
                    .context("missing declared fields callback")?
                    .typed(&caller)?,
                superclass: superclass
                    .context("missing superclass callback")?
                    .typed(&caller)?,
                interfaces: interfaces
                    .context("missing interfaces callback")?
                    .typed(&caller)?,
                name: field_name
                    .context("missing field name callback")?
                    .typed(&caller)?,
            };
            let name = name
                .as_ref()
                .map(|name| units(&mut caller, name))
                .transpose()?;
            let (fields, field) =
                callbacks.query(&mut caller, owner, public != 0, name.as_deref())?;
            match name {
                Some(_) => Ok((None, field)),
                None => Ok((Some(array(&mut caller, &template, &fields)?), None)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::InitializeDefinedStaticField.name(),
        move |mut caller: Caller<'_, T>, id: i32| {
            let (owner, index) = field_location(state(caller.data_mut()), id)?;
            let (image, _) = static_image(&mut caller, state, wasi, owner, index)?;
            initialize(&mut caller, state, image)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::AccessDefinedField.name(),
        move |mut caller: Caller<'_, T>,
              id: i32,
              receiver: Reference,
              write: i32,
              bits: i64,
              value: Reference| {
            access(
                &mut caller,
                state,
                wasi,
                id,
                receiver,
                write != 0,
                bits,
                value,
            )
        },
    )?;
    Ok(())
}

fn read_metadata<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    id: i32,
    query: Query,
    operand: Reference,
) -> Result<Reference> {
    let metadata = query
        .field_metadata()
        .context("invalid field reflection query")?;
    let (owner, position) = field_location(state(caller.data_mut()), id)?;
    let key = ReflectionMetadata::Field { position, metadata };
    let image = reflection_image(caller, state, wasi, owner, key)?;
    let function: TypedFunc<Reference, Reference> = image.get_typed_func(
        &mut *caller,
        &dynamic_class::reflection_export(ReflectionOwner::Field, query),
    )?;
    function.call(caller, operand)
}

fn field_location(runtime: &Runtime, id: i32) -> Result<(i32, usize)> {
    runtime
        .defined_classes
        .fields
        .get(slot(id))
        .and_then(|slot| *slot)
        .context("unknown runtime-defined Java field")
}

struct Callbacks {
    declared: ReadReference,
    superclass: ReadReference,
    interfaces: ReadReference,
    name: ReadReference,
}

impl Callbacks {
    fn query<T>(
        &self,
        caller: &mut Caller<'_, T>,
        owner: Object,
        inherited: bool,
        name: Option<&[u16]>,
    ) -> Result<(Vec<Val>, Option<Object>)> {
        let mut pending = vec![owner];
        let mut seen = Vec::<Object>::new();
        let mut fields = Vec::new();
        'hierarchy: while let Some(owner) = pending.pop() {
            for previous in &seen {
                if Rooted::ref_eq(&*caller, previous, &owner)? {
                    continue 'hierarchy;
                }
            }
            seen.push(owner);
            let owner_ref = Some(owner.to_eqref());
            let declared = read_array(caller, &self.declared, owner_ref)?;
            for value in elements(caller, &declared)? {
                if let Some(name) = name {
                    let field = structure(caller, value)?.context("missing reflected field")?;
                    let field_name = self.name.call(&mut *caller, Some(field.to_eqref()))?;
                    let value = Val::AnyRef(field_name.map(|name| name.to_anyref()));
                    if string_units(caller, value)?.as_deref() == Some(name) {
                        return Ok((fields, Some(field)));
                    }
                } else {
                    fields.push(value);
                }
            }
            if inherited {
                if let Some(superclass) = self.superclass.call(&mut *caller, owner_ref)? {
                    pending.push(
                        superclass
                            .as_struct(&*caller)?
                            .context("invalid superclass mirror")?,
                    );
                }
                let interfaces = read_array(caller, &self.interfaces, owner_ref)?;
                for interface in elements(caller, &interfaces)?.into_iter().rev() {
                    pending
                        .push(structure(caller, interface)?.context("missing interface mirror")?);
                }
            }
        }
        Ok((fields, None))
    }
}

fn access<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    id: i32,
    receiver: Reference,
    write: bool,
    bits: i64,
    value: Reference,
) -> Result<(i64, Reference)> {
    let (owner, index, class) = {
        let runtime = state(caller.data_mut());
        let (owner, index) = field_location(runtime, id)?;
        (
            owner,
            index,
            runtime.defined_classes.classes[&owner].class.clone(),
        )
    };
    let (_, descriptor, flags) = class
        .fields()
        .nth(index)
        .context("missing runtime-defined Java field")?;
    let static_field = i32::from(flags) & i32::from(dynamic_class::STATIC_ACCESS) != 0;
    let mut args = Vec::new();
    if !static_field {
        let receiver = receiver.context("missing runtime-defined field receiver")?;
        args.push(Val::AnyRef(Some(receiver.to_anyref())));
    }
    if write {
        args.push(match descriptor.as_bytes()[0] {
            b'J' => Val::I64(bits),
            b'F' => Val::F32(bits as u32),
            b'D' => Val::F64(bits as u64),
            b'L' | b'[' => Val::AnyRef(value.map(|value| value.to_anyref())),
            _ => Val::I32(bits as i32),
        });
    }
    let mut result = [Val::I32(0)];
    call_storage(
        caller,
        state,
        wasi,
        (owner, index),
        dynamic_class::FieldOperation::new(static_field, write),
        &args,
        &mut result[..usize::from(!write)],
    )?;
    Ok(match result[0] {
        Val::I32(value) => (i64::from(value), None),
        Val::I64(value) => (value, None),
        Val::F32(value) => (i64::from(value), None),
        Val::F64(value) => (value as i64, None),
        Val::AnyRef(value) => (
            0,
            value
                .map(|value| value.as_eqref(&mut *caller))
                .transpose()?
                .flatten(),
        ),
        _ => unreachable!("runtime-defined Java field type"),
    })
}

fn call_storage<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    (owner, index): (i32, usize),
    operation: dynamic_class::FieldOperation,
    args: &[Val],
    results: &mut [Val],
) -> Result<()> {
    let (image, function) = storage_accessor(caller, state, wasi, (owner, index), operation, args)?;
    super::array_classes::call(caller, state, image, function, args, results)
}

fn storage_accessor<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    (owner, index): (i32, usize),
    operation: dynamic_class::FieldOperation,
    args: &[Val],
) -> Result<(Instance, Func)> {
    let (image, instance_members) = if operation.is_static() {
        static_image(caller, state, wasi, owner, index)?
    } else {
        let actual = receiver_class(caller, state, args[0])?
            .context("unknown runtime-defined field receiver")?;
        compiled_image(caller, state, wasi, actual)
            .map_err(|error| wasmtime::format_err!("{error:#}"))?
    };
    if operation.is_static() {
        initialize(caller, state, image)?;
    }
    let export_owner = if instance_members { owner } else { 0 };
    let function = image
        .get_func(
            &mut *caller,
            &dynamic_class::field_export(export_owner, index, operation.write()),
        )
        .context("missing runtime-defined field accessor")?;
    Ok((image, function))
}

fn initialize<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    image: Instance,
) -> Result<()> {
    let initializer = image
        .get_func(&mut *caller, dynamic_class::INITIALIZER)
        .context("missing field declaring class initializer")?;
    super::array_classes::call(caller, state, image, initializer, &[], &mut [])
}

fn static_image<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    owner: i32,
    field: usize,
) -> Result<(Instance, bool)> {
    let definition = state(caller.data_mut())
        .defined_classes
        .classes
        .get_mut(&owner)
        .context("missing static field declaring class")?;
    let class = definition.class.clone();
    if let Some(image) = definition.image {
        return Ok((image, class.has_instance_members()));
    }
    if !class.has_instance_members() {
        return compiled_image(caller, state, wasi, owner)
            .map_err(|error| wasmtime::format_err!("{error:#}"));
    }
    let pending = match definition.static_field_images.entry(field) {
        std::collections::hash_map::Entry::Occupied(entry) => {
            return entry
                .get()
                .map(|image| (image, true))
                .context("recursive compilation of static field");
        }
        std::collections::hash_map::Entry::Vacant(entry) => entry,
    };
    pending.insert(None);
    let image = linkage::compile(
        caller,
        state,
        &class,
        owner,
        dynamic_class::CompileEntry::StaticField(field),
    )
    .and_then(|wasm| instantiate_image(caller, state, wasi, &wasm));
    let images = &mut state(caller.data_mut())
        .defined_classes
        .classes
        .get_mut(&owner)
        .context("missing static field declaring class after linking")?
        .static_field_images;
    match image {
        Ok(image) => {
            images.insert(field, Some(image));
            Ok((image, true))
        }
        Err(error) => {
            images.remove(&field);
            Err(wasmtime::format_err!("{error:#}"))
        }
    }
}

fn receiver_class<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    value: Val,
) -> Result<Option<i32>> {
    let object = structure(caller, value)?.context("invalid runtime-defined field receiver")?;
    if let Some(classify) = super::array_classes::object_classifier(caller) {
        super::array_classes::record_transfer(caller, state, classify, &value)?;
    }
    linkage::receiver_id(caller, state, object)
}

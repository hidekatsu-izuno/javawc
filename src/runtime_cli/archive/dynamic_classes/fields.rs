//! Discover fields by declaring class and access the compiled class's storage.

use javawc::wasm::{
    archive_runtime::{MODULE, module_access},
    dynamic_class,
};
use wasmtime::{Caller, Func, Linker, Rooted, Val, error::Context};

use super::{
    super::{Runtime, WasiAccess},
    GuestArray, Import, Object, Payload, Result, array, char_array, compiled_image, encoded_type,
    linkage,
    public_methods::{ReadReference, Reference, elements, read_array, structure},
    string_units, units,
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
        let classes = &state(caller.data_mut()).defined_classes;
        let &(owner, index) = classes
            .fields
            .get(slot(id))
            .and_then(Option::as_ref)
            .context("unknown runtime-defined Java field")?;
        (owner, index, classes.classes[&owner].class.clone())
    };
    let (_, descriptor, flags) = class
        .fields()
        .nth(index)
        .context("missing runtime-defined Java field")?;
    let static_field = i32::from(flags) & i32::from(dynamic_class::STATIC_ACCESS) != 0;
    let mut args = Vec::new();
    let image_owner = if static_field {
        owner
    } else {
        let receiver = receiver.context("missing runtime-defined field receiver")?;
        let object = receiver
            .as_struct(&*caller)?
            .context("invalid runtime-defined field receiver")?;
        let value = Val::AnyRef(Some(receiver.to_anyref()));
        if let Some(classify) = super::array_classes::object_classifier(caller) {
            super::array_classes::record_transfer(caller, state, classify, &value)?;
        }
        args.push(value);
        linkage::receiver_id(caller, state, object)?
            .context("unknown runtime-defined field receiver")?
    };
    let (image, instance_members) = compiled_image(caller, state, wasi, image_owner)
        .map_err(|error| wasmtime::format_err!("{error:#}"))?;
    if static_field {
        image
            .get_typed_func::<(), ()>(&mut *caller, dynamic_class::INITIALIZER)?
            .call(&mut *caller, ())?;
    }
    let export_owner = if instance_members { owner } else { 0 };
    let function = image
        .get_func(
            &mut *caller,
            &dynamic_class::field_export(export_owner, index, write),
        )
        .context("missing runtime-defined field accessor")?;
    if write {
        args.push(match descriptor.as_bytes()[0] {
            b'J' => Val::I64(bits),
            b'F' => Val::F32(bits as u32),
            b'D' => Val::F64(bits as u64),
            b'L' | b'[' => Val::AnyRef(value.map(|value| value.to_anyref())),
            _ => Val::I32(bits as i32),
        });
        super::array_classes::call(caller, state, image, function, &args, &mut [])?;
        return Ok((0, None));
    }
    let mut result = [Val::I32(0)];
    super::array_classes::call(caller, state, image, function, &args, &mut result)?;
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

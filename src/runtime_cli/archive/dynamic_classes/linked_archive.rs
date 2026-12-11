//! Class files, mirrors, and storage retained by a compiled application archive.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
    sync::Arc,
};

use javawc::{
    java::JavaVersion,
    wasm::{
        archive_runtime::{MODULE, module_access},
        dynamic_class::{self, Class},
    },
};
use wasmtime::{Caller, Extern, Linker, Result, Rooted, Val, WeakGcRef, error::Context};

use super::{
    super::{Runtime, object::PayloadAllocator},
    Definition, GuestArray, Import, Object, Payload, linkage, signature_descriptor,
    signature_parameters, string_units, units,
};

#[derive(Default)]
pub(super) struct ArchiveClasses {
    archives: Vec<zip::ZipArchive<Cursor<Vec<u8>>>>,
    mirrors: HashMap<i32, Vec<i32>>,
    issued: i32,
    pub(super) module_access: module_access::Catalogue,
}

impl ArchiveClasses {
    pub(super) fn read(&mut self, wasm: &[u8]) -> anyhow::Result<()> {
        for payload in wasmparser::Parser::new(0).parse_all(wasm) {
            if let wasmparser::Payload::CustomSection(section) = payload? {
                match section.name() {
                    dynamic_class::ARCHIVE_CLASSES_SECTION => self
                        .archives
                        .push(zip::ZipArchive::new(Cursor::new(section.data().to_vec()))?),
                    module_access::SECTION => {
                        self.module_access.extend(
                            serde_json::from_slice::<module_access::Catalogue>(section.data())?,
                        )
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn class_file(&mut self, key: &[u8; 32]) -> anyhow::Result<Vec<u8>> {
        let name = dynamic_class::binding_member(key);
        for archive in &mut self.archives {
            let mut entry = match archive.by_name(&name) {
                Ok(entry) => entry,
                Err(zip::result::ZipError::FileNotFound) => continue,
                Err(error) => return Err(error.into()),
            };
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            return Ok(bytes);
        }
        anyhow::bail!("missing compiled archive class file {name}")
    }
}

pub(super) fn mirror_id<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    mirror: Object,
    local: i32,
) -> Result<Option<i32>> {
    let records: Vec<_> = {
        let classes = &state(caller.data_mut()).defined_classes;
        classes
            .archive_classes
            .mirrors
            .get(&local)
            .into_iter()
            .flatten()
            .filter_map(|&id| {
                classes
                    .classes
                    .get(&id)
                    .map(|entry| (id, entry.mirror.clone()))
            })
            .collect()
    };
    for (id, candidate) in records {
        if let Some(candidate) = candidate.upgrade(&mut *caller)?
            && Rooted::ref_eq(&*caller, &candidate, &mirror.to_anyref())?
        {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub(in crate::runtime_cli::archive) fn resolve_linked_method<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    method: Object,
    details: GuestArray,
) -> Result<Option<Object>> {
    let [name, parameters, result, owner] = details
        .elems(&mut *caller)?
        .collect::<Vec<_>>()
        .try_into()
        .ok()
        .context("invalid linked method details")?;
    let owner_mirror = owner
        .anyref()
        .flatten()
        .context("missing method's declaring class")?
        .as_struct(&*caller)?
        .context("invalid method's declaring class")?;
    let Some(class_id) = linkage::linkage_id(caller, state, owner_mirror)? else {
        return Ok(None);
    };
    let class = {
        let classes = &state(caller.data_mut()).defined_classes;
        let Some(definition) = classes
            .classes
            .get(&class_id)
            .filter(|entry| entry.archive_key.is_some())
        else {
            return Ok(None);
        };
        Arc::clone(&definition.class)
    };
    let method_name = string_units(caller, name)?.context("missing linked method name")?;
    let method_name = String::from_utf16(&method_name).context("invalid linked method name")?;
    let params = parameters
        .anyref()
        .flatten()
        .context("missing linked method parameters")?
        .as_array(&mut *caller)?
        .context("invalid linked method parameters")?;
    let params =
        signature_parameters(caller, Some(params))?.context("invalid parameter descriptor")?;
    let result_descriptor =
        signature_descriptor(caller, result)?.context("invalid return descriptor")?;
    let (index, member) = class
        .methods()
        .enumerate()
        .find(|(_, method)| {
            method.name == method_name
                && method.result == result_descriptor
                && method
                    .parameters
                    .iter()
                    .copied()
                    .eq(params.iter().map(String::as_str))
        })
        .context("linked method missing from its declaring class")?;
    let classes = &mut state(caller.data_mut()).defined_classes;
    if classes.classes[&class_id].method_ids.is_empty() {
        let slots = classes.method_slots(class.methods().count())?;
        let method_ids = classes.register_methods(class_id, slots);
        classes
            .classes
            .get_mut(&class_id)
            .expect("registered archive class")
            .method_ids = method_ids;
    }
    let id = classes.classes[&class_id].method_ids[index];
    let access = method.payload_field(&mut *caller, 0)?;
    let ty = method.ty(&*caller)?;
    let allocator = PayloadAllocator::new(&mut *caller, ty);
    // The source object keeps its local table index. Only the transient view
    // passed to the runtime invocation adapter uses a store-wide identifier.
    PayloadAllocator::allocate(
        &mut *caller,
        &allocator,
        &[
            access,
            Val::I32(id),
            Val::AnyRef(None),
            owner,
            name,
            parameters,
            result,
            Val::I32(class.reflected_method_flags(member.access)),
            Val::I32(0),
        ],
    )
    .map(Some)
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ReadArchiveClassId.name(),
        move |mut caller: Caller<'_, T>, mirror: Object| {
            let local = mirror
                .payload_field(&mut caller, dynamic_class::MIRROR_ID as usize)?
                .unwrap_i32();
            Ok(mirror_id(&mut caller, state, mirror, local)?.unwrap_or(0))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegisterArchiveClass.name(),
        move |mut caller: Caller<'_, T>,
              mirror: Object,
              loader: Object,
              key: GuestArray,
              parents: GuestArray,
              release: i32,
              preview: i32,
              remap: i32|
              -> Result<()> {
            let resolver = linkage::guest_resolver(&mut caller, &key)?;
            let key = parse_key(&units(&mut caller, &key)?)?;
            let local = mirror
                .payload_field(&mut caller, dynamic_class::MIRROR_ID as usize)?
                .unwrap_i32();
            if mirror_id(&mut caller, state, mirror, local)?.is_some() {
                return Ok(());
            }
            let bytes = state(caller.data_mut())
                .defined_classes
                .archive_classes
                .class_file(&key)
                .map_err(|error| wasmtime::format_err!("{error:#}"))?;
            let target = release
                .to_string()
                .parse::<JavaVersion>()
                .map_err(|error| wasmtime::format_err!("{error}"))?;
            let mut class = Class::read(bytes, target, preview != 0, remap != 0)
                .map_err(|error| wasmtime::format_err!("{error:#}"))?;
            class.enable_instance_members();
            let mut dependencies = Vec::new();
            let parents: Vec<_> = parents.elems(&mut caller)?.collect();
            for parent in parents {
                let parent = parent
                    .unwrap_anyref()
                    .context("missing archive superclass or interface")?
                    .as_struct(&caller)?
                    .context("invalid archive superclass or interface")?;
                let id = linkage::linkage_id(&mut caller, state, parent)?
                    .context("unregistered archive superclass or interface")?;
                dependencies.push(id);
            }
            let mut globals = HashMap::new();
            for field in class
                .static_fields()
                .map(|(name, ty)| format!("field/{name}/{ty}"))
                .chain(["initialization".into(), "initialization-error".into()])
            {
                if let Some(global) = caller
                    .get_export(&dynamic_class::archive_global_export(&key, &field))
                    .and_then(Extern::into_global)
                {
                    globals.insert(field, global);
                }
            }
            let mirror = WeakGcRef::new(&mut caller, mirror.to_anyref())?;
            let loader = WeakGcRef::new(&mut caller, loader.to_anyref())?;
            let classes = &mut state(caller.data_mut()).defined_classes;
            let archive = &mut classes.archive_classes;
            archive.issued = archive
                .issued
                .checked_sub(1)
                .context("archive class identifiers exhausted")?;
            let id = archive.issued;
            archive.mirrors.entry(local).or_default().push(id);
            classes.classes.insert(
                id,
                Definition {
                    class: Arc::new(class),
                    mirror,
                    dependencies,
                    archive_key: Some(key),
                    loader: Some(loader),
                    resolver,
                    globals,
                    class_data_element: None,
                    class_data_classifier: None,
                    image: None,
                    virtual_dispatches: HashMap::new(),
                    method_ids: Vec::new(),
                    field_ids: Vec::new(),
                    preparation: super::preparation::Preparation::default(),
                },
            );
            Ok(())
        },
    )?;
    Ok(())
}

fn parse_key(units: &[u16]) -> Result<[u8; 32]> {
    let mut hash = [0; 32];
    if units.len() != 2 * hash.len() {
        return Err(wasmtime::format_err!("invalid archive class key"));
    }
    for (byte, pair) in hash.iter_mut().zip(units.chunks_exact(2)) {
        let high = char::from_u32(u32::from(pair[0]))
            .and_then(|ch| ch.to_digit(16))
            .context("invalid archive class key")?;
        let low = char::from_u32(u32::from(pair[1]))
            .and_then(|ch| ch.to_digit(16))
            .context("invalid archive class key")?;
        *byte = ((high << 4) | low) as u8;
    }
    Ok(hash)
}

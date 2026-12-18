//! Store-local JarURLConnection cache. Only successful, cacheable connections
//! retain a strong Java reference. ZipFile.close releases that root.
use super::{GuestArray, Handle, Import, MODULE, Runtime, archive, units};
use crate::runtime_cli::archive::object::StructKey;
use std::{collections::HashMap, sync::Arc};
use wasmtime::{Caller, Linker, OwnedRooted, Result, Rooted, StructRef};

#[derive(Hash, PartialEq, Eq)]
pub(super) struct Key {
    class: StructKey,
    // Embedded images may expose different archives under the same URL.
    resource: i64,
    address: Vec<u16>,
}

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct JarUrlCache {
    files: HashMap<Arc<Key>, OwnedRooted<StructRef>>,
}

impl JarUrlCache {
    pub(super) fn evict(&mut self, key: &Arc<Key>) {
        // A late close must not evict a newer handle with the same URL.
        if self
            .files
            .get_key_value(key)
            .is_some_and(|(current, _)| Arc::ptr_eq(current, key))
        {
            self.files.remove(key);
        }
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JarUrlLookup.name(),
        move |mut caller: Caller<'_, T>, index: i64, url: GuestArray| -> Result<(i64, i32)> {
            let address = units(&mut caller, &url)?;
            let store = runtime(caller.data_mut()).defined_classes.resources();
            Ok(
                match store
                    .jar_url_kind(index, &address)
                    .map_err(|e| wasmtime::format_err!("{e:#}"))?
                {
                    None => (0, 0),
                    Some((key, kind)) => (key, i32::from(kind) + 1),
                },
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::BootJarCacheClear.name(),
        move |mut caller: Caller<'_, T>| {
            // Boot's handler cache is shared by nested URLs. Ordinary JAR
            // connections and files still held by application code survive.
            const PREFIX: &str = "nested:";
            runtime(caller.data_mut())
                .jar_url_cache
                .files
                .retain(|key, _| {
                    !key.address
                        .iter()
                        .copied()
                        .take(PREFIX.len())
                        .eq(PREFIX.encode_utf16())
                });
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JarUrlCacheGet.name(),
        move |mut caller: Caller<'_, T>,
              url: GuestArray,
              resource: i64,
              template: Rooted<StructRef>|
              -> Result<Option<Rooted<StructRef>>> {
            let key = Key {
                class: StructKey(template.ty(&caller)?),
                resource,
                address: units(&mut caller, &url)?,
            };
            let file = runtime(caller.data_mut())
                .jar_url_cache
                .files
                .get(&key)
                .cloned();
            Ok(file.map(|root| root.to_rooted(&mut caller)))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JarUrlCachePut.name(),
        move |mut caller: Caller<'_, T>,
              url: GuestArray,
              resource: i64,
              file: Rooted<StructRef>,
              handle: Handle|
              -> Result<()> {
            let key = Arc::new(Key {
                class: StructKey(file.ty(&caller)?),
                resource,
                address: units(&mut caller, &url)?,
            });
            let root = file.to_owned_rooted(&mut caller)?;
            let archive = archive(&caller, &handle)?;
            wasmtime::ensure!(
                archive.url_key.set(key.clone()).is_ok(),
                "JAR already cached"
            );
            let cache = &mut runtime(caller.data_mut()).jar_url_cache.files;
            // Another connection may have finished opening this URL first.
            // The first cached instance keeps its own close notification.
            cache.entry(key).or_insert(root);
            Ok(())
        },
    )?;
    Ok(())
}

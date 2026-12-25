//! Java session views over the TLS connection's native metadata.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use crate::runtime_cli::archive::object::{Payload as _, PayloadAllocator, PayloadType as _};

pub(super) mod sni;
mod values;

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

use unjw::wasm::archive_runtime::{self as abi, Import, crypto as jca};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, GcHeapOutOfMemory, Linker, OwnedRooted, Result,
    Rooted, StructRef, Val, error::Context,
};

use super::{GuestArray, Handle, Tls, state, tls};
use crate::runtime_cli::{
    archive::{
        Runtime,
        http::{char_array, units},
    },
    http_io::{GuestBytes, bytes_array},
};

type RuntimeAccessor<T> = fn(&mut T) -> &mut Runtime;

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Bindings {
    roots: HashMap<usize, BindingRoot>,
    next_sweep: Option<Instant>,
}

struct BindingRoot {
    owner: Weak<tls::Session>,
    object: OwnedRooted<StructRef>,
    sessions: HashMap<usize, SessionView>,
}

struct SessionView {
    session: Weak<tls::Session>,
    object: OwnedRooted<StructRef>,
}

impl Bindings {
    fn sweep(&mut self, force: bool) {
        let now = Instant::now();
        if force || self.next_sweep.is_none_or(|next| next <= now) {
            self.roots.retain(|_, root| {
                let retained = root
                    .owner
                    .upgrade()
                    .is_some_and(|owner| owner.retains_bindings());
                if retained {
                    root.sessions.retain(|_, view| {
                        view.session
                            .upgrade()
                            .is_some_and(|session| session.is_cached())
                    });
                }
                retained
            });
            self.next_sweep = Some(now + Duration::from_secs(1));
        }
    }

    fn forget(&mut self, session: &Arc<tls::Session>) {
        self.roots
            .remove(&(Arc::as_ptr(session.binding_origin()) as usize));
    }
}

pub(super) fn data<'a, S: 'static, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a S> {
    crate::runtime_cli::archive::host_ref::<S, _>(caller, &handle, "invalid TLS session reference")
}

fn session<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: Option<&Handle>,
) -> Result<Option<&'a tls::Session>> {
    Ok(session_ref(caller, handle)?.map(Arc::as_ref))
}

fn session_ref<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: Option<&Handle>,
) -> Result<Option<&'a Arc<tls::Session>>> {
    handle
        .map(|handle| data::<Arc<tls::Session>, _>(caller, handle))
        .transpose()
}

pub(super) fn observation<T>(
    caller: &mut Caller<'_, T>,
    view: Option<(i32, Arc<tls::Session>)>,
) -> Result<(i32, Option<Handle>)> {
    match view {
        Some((stage, session)) => Ok((stage, Some(ExternRef::new(caller, session)?))),
        None => Ok((0, None)),
    }
}

pub(in crate::runtime_cli) fn guest<T>(
    caller: &mut Caller<'_, T>,
    session: Arc<tls::Session>,
    object: &Rooted<StructRef>,
    text: &Rooted<StructRef>,
    chars: &GuestArray,
    runtime: Option<RuntimeAccessor<T>>,
    mutable: bool,
) -> Result<Rooted<StructRef>> {
    let object_type = object.ty(&*caller)?;
    let origin = session.binding_origin();
    let origin_key = Arc::as_ptr(origin) as usize;
    let session_key = Arc::as_ptr(&session) as usize;
    let cached_view = mutable && session.is_cached();
    let weak_session = cached_view.then(|| Arc::downgrade(&session));
    let bindings = if object_type.payload_field(5).is_some() {
        let template = object
            .payload_field(&mut *caller, 5)?
            .anyref()
            .flatten()
            .context("missing SSLSession bindings template")?
            .rooted_struct(&mut *caller)?
            .context("invalid SSLSession bindings template")?;
        Some(if let Some(runtime) = runtime {
            let roots = &mut runtime(caller.data_mut()).tls_bindings;
            // Retain guest values and canonical mutable views for the native cache's lifetime.
            roots.sweep(false);
            let existing = roots.roots.get(&origin_key);
            if let Some(view) = existing
                .and_then(|entry| entry.sessions.get(&session_key))
                .filter(|_| cached_view)
                .map(|view| view.object.clone())
            {
                return Ok(view.to_rooted(&mut *caller));
            }
            if let Some(state) = existing.map(|entry| entry.object.clone()) {
                state.to_rooted(&mut *caller)
            } else {
                if origin.retains_bindings() {
                    let rooted = template.to_owned_rooted(&mut *caller)?;
                    runtime(caller.data_mut()).tls_bindings.roots.insert(
                        origin_key,
                        BindingRoot {
                            owner: Arc::downgrade(origin),
                            object: rooted,
                            sessions: HashMap::new(),
                        },
                    );
                }
                template
            }
        } else {
            template
        })
    } else {
        None
    };
    let mut fields = session_fields(caller, &session, text, chars)?;
    if object_type.payload_field(4).is_some() {
        fields.push(Val::ExternRef(Some(ExternRef::new(&mut *caller, session)?.into())));
    }
    if let Some(bindings) = bindings {
        fields.push(Val::AnyRef(Some(bindings.to_anyref().into())));
    }
    let object = PayloadAllocator::new(&mut *caller, object_type);
    let object = PayloadAllocator::allocate(&mut *caller, &object, &fields)?;
    if let Some(runtime) = runtime
        && let Some(session) = weak_session
        && bindings.is_some()
        && runtime(caller.data_mut())
            .tls_bindings
            .roots
            .contains_key(&origin_key)
    {
        let view = object.to_owned_rooted(&mut *caller)?;
        if let Some(root) = runtime(caller.data_mut())
            .tls_bindings
            .roots
            .get_mut(&origin_key)
        {
            root.sessions.insert(
                session_key,
                SessionView {
                    session,
                    object: view,
                },
            );
        }
    }
    Ok(object)
}

fn session_fields<T>(
    caller: &mut Caller<'_, T>,
    session: &tls::Session,
    text: &Rooted<StructRef>,
    chars: &GuestArray,
) -> Result<Vec<Val>> {
    let text_type = text.ty(&*caller)?;
    let string = PayloadAllocator::new(&mut *caller, text_type);
    let mut fields = Vec::with_capacity(6);
    for value in [
        Some(session.protocol),
        Some(session.cipher),
        session.host.as_deref(),
    ] {
        let value = value
            .map(|value| {
                let chars = char_array(caller, chars, value.encode_utf16())?;
                let payload = Val::AnyRef(Some(chars.to_anyref().into()));
                Ok::<_, wasmtime::Error>(
                    PayloadAllocator::allocate(&mut *caller, &string, &[payload])?.to_anyref(),
                )
            })
            .transpose()?;
        fields.push(Val::AnyRef(value.map(Into::into)));
    }
    fields.push(Val::I32(session.port));
    Ok(fields)
}

fn update_handshake_view<T>(
    caller: &mut Caller<'_, T>,
    handle: Handle,
    object: Rooted<StructRef>,
    stage: i32,
    runtime: RuntimeAccessor<T>,
) -> Result<()> {
    let session = Arc::clone(data::<Arc<tls::Session>, _>(caller, &handle)?);
    let old = object.payload_field(&mut *caller, 4)?;
    let old_rooted = old
        .externref()
        .flatten()
        .map(|h| h.to_rooted(&mut *caller))
        .transpose()?;
    let old = session_ref(caller, old_rooted.as_ref())?;
    if old.is_none_or(|old| !Arc::ptr_eq(old, &session)) {
        let text = component(caller, &object, 0)?;
        let chars = text.payload_field(&mut *caller, 0)?;
        let chars = chars
            .anyref()
            .flatten()
            .context("missing SSLSession character data")?
            .rooted_array(&mut *caller)?
            .context("invalid SSLSession character data")?;
        let fields = session_fields(caller, &session, &text, &chars)?;
        for (index, value) in fields.into_iter().enumerate() {
            object.set_payload_field(&mut *caller, index, value)?;
        }
        object.set_payload_field(&mut *caller, 4, Val::ExternRef(Some(handle.into())))?;
    }
    if stage == jca::SESSION_ESTABLISHED && session.is_cached() {
        let origin = session.binding_origin();
        let origin_key = Arc::as_ptr(origin) as usize;
        let roots = &mut runtime(caller.data_mut()).tls_bindings;
        roots.sweep(false);
        let old = roots.roots.get(&origin_key).map(|root| root.object.clone());
        let bindings = if let Some(old) = old {
            let rooted = old.to_rooted(&mut *caller);
            object.set_payload_field(&mut *caller, 5, Val::AnyRef(Some(rooted.to_anyref().into())))?;
            old
        } else {
            component(caller, &object, 5)?.to_owned_rooted(&mut *caller)?
        };
        let rooted = object.to_owned_rooted(&mut *caller)?;
        let root = runtime(caller.data_mut())
            .tls_bindings
            .roots
            .entry(origin_key)
            .or_insert_with(|| BindingRoot {
                owner: Arc::downgrade(origin),
                object: bindings,
                sessions: HashMap::new(),
            });
        root.sessions.insert(
            Arc::as_ptr(&session) as usize,
            SessionView {
                session: Arc::downgrade(&session),
                object: rooted,
            },
        );
    }
    Ok(())
}

fn component<T>(
    caller: &mut Caller<'_, T>,
    object: &Rooted<StructRef>,
    field: usize,
) -> Result<Rooted<StructRef>> {
    object
        .payload_field(&mut *caller, field)?
        .anyref()
        .flatten()
        .context("missing SSLSession component")?
        .rooted_struct(&mut *caller)?
        .context("invalid SSLSession component")
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: RuntimeAccessor<T>) -> Result<()> {
    values::link(linker)?;
    sni::link(linker)?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsExportKeyingMaterial.name(),
        export_keying_material::<T>,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSignatureSchemes.name(),
        |mut caller: Caller<'_, T>,
         handle: Option<Handle>,
         peer: i32,
         array: GuestArray,
         text: Rooted<StructRef>| {
            let session = session_ref(&caller, handle.as_ref())?.cloned();
            let schemes = session
                .as_deref()
                .map_or(&[][..], |session| session.signature_algorithms(peer != 0));
            super::engine::java_names(&mut caller, &array, &text, schemes.iter().copied())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionStatuses.name(),
        |mut caller: Caller<'_, T>,
         handle: Option<Handle>,
         objects: GuestArray,
         bytes: GuestArray| {
            let session = session_ref(&caller, handle.as_ref())?.cloned();
            let statuses = session
                .as_deref()
                .map_or(&[][..], tls::Session::status_responses);
            let mut values = Vec::with_capacity(statuses.len());
            for status in statuses {
                values.push(Val::AnyRef(Some(
                    bytes_array(&mut caller, &bytes, status)?.to_anyref().into(),
                )));
            }
            let ty = objects.ty(&caller)?;
            let pre = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &pre, &values)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionView.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              object: Rooted<StructRef>,
              text: Rooted<StructRef>,
              chars: GuestArray| {
            let session = Arc::clone(data::<Arc<tls::Session>, _>(&caller, &handle)?);
            guest(
                &mut caller,
                session,
                &object,
                &text,
                &chars,
                Some(runtime),
                true,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsUpdateHandshakeView.name(),
        move |mut caller: Caller<'_, T>, session: Handle, object: Rooted<StructRef>, stage: i32| {
            update_handshake_view(&mut caller, session, object, stage, runtime)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsContextFor.name(),
        |mut caller: Caller<'_, T>, context: Handle, server: i32| {
            let tls = state::<Tls, _>(&caller, &context)?;
            let context = Arc::clone(tls.lock_unpoisoned().sessions.get(server != 0));
            ExternRef::new(&mut caller, context)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionState.name(),
        move |mut caller: Caller<'_, T>, handle: Option<Handle>, operation: i32| {
            let Some(handle) = handle.as_ref() else {
                return Ok(0i64);
            };
            let session = data::<Arc<tls::Session>, _>(&caller, handle)?;
            Ok(match operation {
                jca::SESSION_CREATION => session.created_ms,
                jca::SESSION_LAST_ACCESS => session.last_access_ms(),
                jca::SESSION_VALID => i64::from(session.is_valid()),
                jca::SESSION_INVALIDATE => {
                    let session = Arc::clone(session);
                    session.invalidate();
                    runtime(caller.data_mut()).tls_bindings.forget(&session);
                    0
                }
                _ => 0,
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionId.name(),
        |mut caller: Caller<'_, T>, handle: Option<Handle>, template: GuestArray| {
            let id = session(&caller, handle.as_ref())?
                .map_or_else(Vec::new, |session| session.id().to_vec());
            bytes_array(&mut caller, &template, &id)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionContext.name(),
        |mut caller: Caller<'_, T>, handle: Option<Handle>| {
            let context = session(&caller, handle.as_ref())?.and_then(tls::Session::context);
            context
                .map(|context| ExternRef::new(&mut caller, context))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionEqual.name(),
        |caller: Caller<'_, T>, left: Option<Handle>, right: Option<Handle>| {
            let left = session(&caller, left.as_ref())?.map_or(&[][..], tls::Session::id);
            let right = session(&caller, right.as_ref())?.map_or(&[][..], tls::Session::id);
            Ok(i32::from(left == right))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsSessionHash.name(),
        |caller: Caller<'_, T>, handle: Option<Handle>| {
            let id = session(&caller, handle.as_ref())?.map_or(&[][..], tls::Session::id);
            Ok(id.iter().fold(1i32, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(i32::from(*byte as i8))
            }))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsCacheControl.name(),
        move |mut caller: Caller<'_, T>, handle: Handle, operation: i32, value: i32| {
            let context = data::<Arc<tls::SessionContext>, _>(&caller, &handle)?;
            Ok(match operation {
                jca::CACHE_GET_SIZE => context.size(),
                jca::CACHE_GET_TIMEOUT => context.timeout(),
                jca::CACHE_SET_SIZE if value >= 0 => {
                    context.set_size(value);
                    runtime(caller.data_mut()).tls_bindings.sweep(true);
                    0
                }
                jca::CACHE_SET_TIMEOUT if value >= 0 => {
                    context.set_timeout(value);
                    runtime(caller.data_mut()).tls_bindings.sweep(true);
                    0
                }
                _ => -1,
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsCacheLookup.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              id: GuestArray,
              object: Rooted<StructRef>,
              text: Rooted<StructRef>,
              chars: GuestArray| {
            let length = id.len(&caller)?;
            // TLS session identifiers carry at most 32 bytes.
            if length > 32 {
                return Ok(None);
            }
            let bytes = GuestBytes::new(&caller, &id, 0, length as i32)?;
            let mut id = [0; 32];
            let id = &mut id[..length as usize];
            bytes.copy_to(&mut caller, 0, id)?;
            let session = data::<Arc<tls::SessionContext>, _>(&caller, &handle)?.lookup(id);
            session
                .map(|session| {
                    guest(
                        &mut caller,
                        session,
                        &object,
                        &text,
                        &chars,
                        Some(runtime),
                        true,
                    )
                })
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TlsCacheIds.name(),
        |mut caller: Caller<'_, T>, handle: Handle, array: GuestArray, bytes: GuestArray| {
            let ids = data::<Arc<tls::SessionContext>, _>(&caller, &handle)?.ids();
            let mut values = Vec::with_capacity(ids.len());
            for id in ids {
                values.push(Val::AnyRef(Some(
                    bytes_array(&mut caller, &bytes, &id)?.to_anyref().into(),
                )));
            }
            let ty = array.ty(&caller)?;
            let pre = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &pre, &values)
        },
    )?;
    Ok(())
}

fn export_keying_material<T>(
    mut caller: Caller<'_, T>,
    session: Option<Handle>,
    label: GuestArray,
    context: Option<GuestArray>,
    length: i32,
    template: GuestArray,
) -> Result<(i32, Option<GuestArray>)> {
    let Some(length) = u32::try_from(length).ok().filter(|length| *length != 0) else {
        return Ok((jca::EXPORT_LENGTH, None));
    };
    let Some(session) = session_ref(&caller, session.as_ref())?.cloned() else {
        return Ok((jca::EXPORT_UNSUPPORTED, None));
    };
    let label: String = char::decode_utf16(units(&mut caller, &label)?)
        .map(|unit| unit.unwrap_or('?'))
        .collect();
    let context = if let Some(context) = context {
        let context_size = context.len(&caller)?;
        if context_size > u32::from(u16::MAX) {
            return Ok((jca::EXPORT_CONTEXT, None));
        }
        let context = GuestBytes::new(&caller, &context, 0, context_size as i32)?;
        let mut bytes = vec![0; context.len()];
        context.copy_to(&mut caller, 0, &mut bytes)?;
        Some(bytes)
    } else {
        None
    };
    let request = match session.export(label.as_bytes(), context.as_deref(), length as usize) {
        Ok(request) => request,
        Err(error) => {
            use tls::ExportError::*;
            let status = match error {
                Label => jca::EXPORT_LABEL,
                Context => jca::EXPORT_CONTEXT,
                Length => jca::EXPORT_LENGTH,
                Missing => jca::EXPORT_MISSING,
                Unsupported => jca::EXPORT_UNSUPPORTED,
                ExtendedMasterRequired => jca::EXPORT_EXTENDED_MASTER_REQUIRED,
                ReservedLabel => jca::EXPORT_RESERVED_LABEL,
            };
            return Ok((status, None));
        }
    };
    let ty = template.ty(&caller)?;
    let pre = ArrayRefPre::new(&mut caller, ty);
    let output = match ArrayRef::new(&mut caller, &pre, &Val::I32(0), length) {
        Ok(output) => output,
        Err(error) if error.is::<GcHeapOutOfMemory<()>>() => {
            return Ok((jca::EXPORT_MEMORY, None));
        }
        Err(error) => return Err(error),
    };
    let mut offset = 0;
    let exported = request.generate::<wasmtime::Error>(|bytes| {
        output.copy_i8_range_from_slice(&mut caller, offset, bytes)?;
        offset += bytes.len() as u32;
        Ok(())
    });
    if exported.is_err() {
        return Ok((jca::EXPORT_FAILED, None));
    }
    Ok((0, Some(output)))
}

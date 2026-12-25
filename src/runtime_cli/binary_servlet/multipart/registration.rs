//! Request-time lookup of a servlet's programmatically configured multipart options.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use unjw::wasm::archive_runtime::{Import, MODULE, MultipartConfig};
use wasmtime::{Caller, EqRef, Func, Linker, OwnedRooted, Result, Rooted, TypedFunc};

use super::{Host, string};
use crate::runtime_cli::archive::object::Payload;

type GuestObject = Option<Rooted<EqRef>>;

#[derive(Clone)]
pub(in crate::runtime_cli::binary_servlet) struct RegisteredConfig {
    object: OwnedRooted<EqRef>,
    location: TypedFunc<GuestObject, GuestObject>,
    max_file_size: TypedFunc<GuestObject, i64>,
    max_request_size: TypedFunc<GuestObject, i64>,
    threshold: TypedFunc<GuestObject, i32>,
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(MODULE, Import::ServletSetMultipartConfig.name(), register)?;
    Ok(())
}

fn register(
    mut caller: Caller<'_, Host>,
    slot: i32,
    object: GuestObject,
    location: Option<Func>,
    max_file_size: Option<Func>,
    max_request_size: Option<Func>,
    threshold: Option<Func>,
) -> Result<i32> {
    if !caller.data().starting {
        return Ok(0);
    }
    let (
        Some(object),
        Some(location),
        Some(max_file_size),
        Some(max_request_size),
        Some(threshold),
    ) = (object, location, max_file_size, max_request_size, threshold)
    else {
        wasmtime::bail!("missing MultipartConfigElement or its getter callbacks");
    };
    let config = RegisteredConfig {
        object: object.to_owned_rooted(&mut caller)?,
        location: location.typed(&caller)?,
        max_file_size: max_file_size.typed(&caller)?,
        max_request_size: max_request_size.typed(&caller)?,
        threshold: threshold.typed(&caller)?,
    };
    Ok(i32::from(
        caller.data_mut().routing.set_multipart_config(slot, config),
    ))
}

impl RegisteredConfig {
    pub(super) fn resolve(&self, caller: &mut Caller<'_, Host>) -> Result<MultipartConfig> {
        let object = Some(self.object.to_rooted(&mut *caller));
        let location = if let Some(location) = self.location.call(&mut *caller, object)? {
            let location = location.unwrap_rooted_struct(&mut *caller)?;
            let contents = location.payload_field(&mut *caller, 0)?;
            let chars = contents
                .unwrap_anyref()
                .ok_or_else(|| wasmtime::Error::msg("invalid multipart location String"))?;
            let chars = chars.unwrap_rooted_array(&mut *caller)?;
            string(caller, &chars)?
        } else {
            String::new()
        };
        let file_size_threshold = self.threshold.call(&mut *caller, object)?.max(0);
        let max_file_size = self.max_file_size.call(&mut *caller, object)?;
        let max_request_size = self.max_request_size.call(caller, object)?;
        Ok(MultipartConfig {
            location,
            max_file_size,
            max_request_size,
            file_size_threshold,
        })
    }
}

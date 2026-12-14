//! Default Servlet for the deployment's embedded document root.

mod semantics;

use hyper::{
    Method, StatusCode,
    header::{self, HeaderValue},
};
use javawc::wasm::archive_runtime::{
    self as abi, Import,
    web::{File, Resources},
};
use wasmtime::{Caller, ExternRef, Linker, Rooted, error::Context};

use super::{
    Exchange, GuestArray, Host, RedirectBody, char_array, error,
    response_output::{COPY_SIZE, Mode, flush_pending},
};
use crate::runtime_cli::{archive::TextEncoding, http_io::bytes_array};
pub(super) use semantics::Validators;
use semantics::{Part, Plan};

const ALLOW: &str = "OPTIONS, GET, HEAD, POST";
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

pub(super) fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap(abi::MODULE, Import::ServletStatic.name(), service)?;
    linker.func_wrap(abi::MODULE, Import::ServletStaticPrepare.name(), prepare)?;
    linker.func_wrap(abi::MODULE, Import::ServletStaticText.name(), text)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletStaticPlan.name(),
        prepare_plan::<false, false>,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletStaticResponse.name(),
        prepare_plan::<true, false>,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletStaticRedispatch.name(),
        prepare_plan::<true, true>,
    )?;
    linker.func_wrap(abi::MODULE, Import::ServletStaticHeader.name(), plan_header)?;
    linker.func_wrap(abi::MODULE, Import::ServletStaticPart.name(), plan_part)?;
    Ok(())
}

type PlanHandle = Rooted<ExternRef>;
type Prepared = (i32, i32, i32, i64, Option<PlanHandle>);

enum GuestPlan {
    File { plan: Plan, offset: i32 },
    Missing(String),
}

fn prepare_plan<const REPORT_MISSING: bool, const ERROR_REDISPATCH: bool>(
    mut caller: Caller<'_, Host>,
    token: i64,
    direct: i32,
) -> wasmtime::Result<Prepared> {
    let Host {
        archive,
        routing,
        exchange,
        resources,
        ..
    } = caller.data_mut();
    let (Some(web), Some(exchange)) = (routing.web.as_ref(), exchange.as_mut()) else {
        return Ok((0, 0, 0, 0, None));
    };
    if exchange.token != token {
        return Ok((0, 0, 0, 0, None));
    }
    if REPORT_MISSING
        && let Some((status, message)) = missing_resource(web, exchange, ERROR_REDISPATCH)
    {
        let handle = message
            .map(|message| ExternRef::new(&mut caller, GuestPlan::Missing(message)))
            .transpose()?;
        return Ok((0, 0, status, 0, handle));
    }
    let Some((path, file, head)) = select(web, exchange) else {
        return Ok((0, 0, 0, 0, None));
    };
    let entry = resources
        .id(path)
        .context("missing static file catalogue entry")?;
    let (offset, validators) = resources
        .static_metadata(entry)
        .context("missing static file metadata")?;
    let fresh = exchange.body.is_empty() && !exchange.including() && !exchange.is_committed();
    let byte_output = exchange.output != Mode::Writer;
    let plan = if fresh && exchange.status == StatusCode::OK {
        Plan::select(
            file,
            validators,
            exchange.dispatch_method(),
            &exchange.request_headers,
            byte_output,
        )?
    } else {
        Plan::full(file.len())
    };
    let length = plan.len();
    if direct != 0 && (head || length == 0 || byte_output) {
        apply_plan(file, fresh, &plan, exchange)?;
        if !head && length != 0 {
            exchange.output = Mode::Stream;
            write_plan(&mut caller, token, entry, &plan)?;
        } else {
            flush_pending(&mut caller, token)?;
        }
        return Ok((0, 0, 0, 0, None));
    }
    let flags = response_flags(
        file,
        exchange,
        head,
        fresh && plan.has_representation(),
        archive.resources(),
    )?;
    let flags = if plan.status == Some(StatusCode::PARTIAL_CONTENT) {
        (flags & !(abi::SERVLET_STATIC_TEXT | abi::SERVLET_STATIC_WRITER_LENGTH))
            | if plan.multipart_type.is_some() {
                abi::SERVLET_STATIC_MULTIPART
            } else {
                0
            }
    } else {
        flags
    };
    let status = plan.status.map_or(0, |status| i32::from(status.as_u16()));
    let handle = ExternRef::new(&mut caller, GuestPlan::File { plan, offset })?;
    Ok((entry, flags, status, i64::try_from(length)?, Some(handle)))
}

fn plan_header(
    mut caller: Caller<'_, Host>,
    handle: PlanHandle,
    index: i32,
    template: GuestArray,
) -> wasmtime::Result<(Option<GuestArray>, Option<GuestArray>)> {
    let plan = match guest_plan(&caller, &handle)? {
        GuestPlan::File { plan, .. } => plan,
        GuestPlan::Missing(message) if index == abi::SERVLET_STATIC_ERROR_MESSAGE => {
            let message = message.clone();
            return char_array(&mut caller, &template, message.encode_utf16())
                .map(|value| (None, Some(value)));
        }
        GuestPlan::Missing(_) => return Ok((None, None)),
    };
    if index == -1 {
        let value = plan.multipart_type.clone();
        let value = value
            .map(|value| char_array(&mut caller, &template, value.encode_utf16()))
            .transpose()?;
        return Ok((None, value));
    }
    let Some((name, value)) = usize::try_from(index)
        .ok()
        .and_then(|index| plan.headers.get(index))
        .cloned()
    else {
        return Ok((None, None));
    };
    let name = char_array(&mut caller, &template, name.encode_utf16())?;
    let value = char_array(&mut caller, &template, value.encode_utf16())?;
    Ok((Some(name), Some(value)))
}

fn plan_part(
    mut caller: Caller<'_, Host>,
    handle: PlanHandle,
    index: i32,
    template: GuestArray,
) -> wasmtime::Result<(i32, i32, Option<GuestArray>)> {
    let GuestPlan::File { plan, offset } = guest_plan(&caller, &handle)? else {
        return Ok((0, 0, None));
    };
    let part = usize::try_from(index)
        .ok()
        .and_then(|index| plan.parts.get(index));
    match part {
        Some(Part::File(range)) => Ok((
            offset + i32::try_from(range.start)?,
            i32::try_from(range.len())?,
            None,
        )),
        Some(Part::Framing(bytes)) => {
            let length = i32::try_from(bytes.len())?;
            let bytes = bytes.clone();
            Ok((
                0,
                length,
                Some(bytes_array(&mut caller, &template, &bytes)?),
            ))
        }
        None => Ok((0, 0, None)),
    }
}

fn guest_plan<'a>(
    caller: &'a Caller<'_, Host>,
    handle: &PlanHandle,
) -> wasmtime::Result<&'a GuestPlan> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid static response plan")
}

fn apply_plan(
    file: &File,
    fresh: bool,
    plan: &Plan,
    exchange: &mut Exchange,
) -> wasmtime::Result<()> {
    for (name, value) in &plan.headers {
        exchange
            .headers
            .set(name.parse()?, HeaderValue::from_str(value)?, name);
    }
    if let Some(status) = plan.status {
        if status.is_client_error() {
            exchange.send_error(i32::from(status.as_u16()), None);
            return Ok(());
        }
        exchange.status(i32::from(status.as_u16()));
    }
    if !plan.has_representation() {
        exchange.headers.remove(header::CONTENT_LENGTH);
        return Ok(());
    }
    if !exchange.including() && !exchange.is_committed() {
        if let Some(mime) = &plan.multipart_type {
            exchange
                .headers
                .insert(header::CONTENT_TYPE, HeaderValue::from_str(mime)?);
        } else if !exchange.headers.contains_key(header::CONTENT_TYPE)
            && !file.content_type.is_empty()
            && let Ok(value) = HeaderValue::from_str(&file.content_type)
        {
            exchange.headers.insert(header::CONTENT_TYPE, value);
        }
        if fresh {
            exchange
                .headers
                .insert(header::CONTENT_LENGTH, HeaderValue::from(plan.len()));
        }
    }
    Ok(())
}

fn write_plan(
    caller: &mut Caller<'_, Host>,
    token: i64,
    resource: i32,
    plan: &Plan,
) -> wasmtime::Result<()> {
    for part in &plan.parts {
        for start in (0..part.len()).step_by(COPY_SIZE) {
            let end = (start + COPY_SIZE).min(part.len());
            let Host {
                archive,
                routing,
                exchange,
                resources,
                ..
            } = caller.data_mut();
            let Some(exchange) = exchange
                .as_mut()
                .filter(|exchange| exchange.token == token && !exchange.closed)
            else {
                return Ok(());
            };
            let bytes = match part {
                Part::File(range) => {
                    let path = resources
                        .file_path(resource)
                        .context("missing static file path")?;
                    let file = routing
                        .web
                        .as_ref()
                        .and_then(|web| web.static_file(path))
                        .context("missing static file data")?;
                    file.range(archive.resources(), range.start + start..range.start + end)
                        .map_err(|e| wasmtime::format_err!("{e:#}"))?
                }
                Part::Framing(bytes) => bytes::Bytes::copy_from_slice(&bytes[start..end]),
            };
            exchange.write_bytes(&bytes);
            if !flush_pending(caller, token)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn service(mut caller: Caller<'_, Host>, token: i64) -> wasmtime::Result<()> {
    let Host {
        routing,
        exchange,
        archive,
        ..
    } = caller.data_mut();
    if let (Some(web), Some(exchange)) = (routing.web.as_ref(), exchange.as_mut())
        && exchange.token == token
    {
        if let Some((_, file, head)) = select(web, exchange) {
            serve_direct(file, head, exchange, archive.resources())?;
        }
    }
    flush_pending(&mut caller, token)?;
    Ok(())
}

fn prepare(mut caller: Caller<'_, Host>, token: i64, direct: i32) -> wasmtime::Result<(i32, i32)> {
    let Host {
        archive,
        routing,
        exchange,
        resources,
        ..
    } = caller.data_mut();
    let (Some(web), Some(exchange)) = (routing.web.as_ref(), exchange.as_mut()) else {
        return Ok((0, 0));
    };
    if exchange.token != token {
        return Ok((0, 0));
    }
    let Some((path, file, head)) = select(web, exchange) else {
        return Ok((0, 0));
    };
    if direct != 0 && (head || file.is_empty() || exchange.output != Mode::Writer) {
        if !head && !file.is_empty() {
            exchange.output = Mode::Stream;
        }
        serve_direct(file, head, exchange, archive.resources())?;
        flush_pending(&mut caller, token)?;
        return Ok((0, 0));
    }
    let length = exchange.body.is_empty() && !exchange.including() && !exchange.is_committed();
    Ok((
        resources.id(path).unwrap_or(0),
        response_flags(file, exchange, head, length, archive.resources())?,
    ))
}

fn response_flags(
    file: &File,
    exchange: &Exchange,
    head: bool,
    length: bool,
    store: &mut abi::resources::Store,
) -> wasmtime::Result<i32> {
    let mut flags = if head { abi::SERVLET_STATIC_HEAD } else { 0 };
    if length {
        flags |= abi::SERVLET_STATIC_LENGTH;
    }
    let mime = file.content_type.split(';').next().unwrap_or_default();
    if mime.is_empty()
        || mime.starts_with("text/")
        || mime.ends_with("xml")
        || mime.contains("/javascript")
    {
        flags |= abi::SERVLET_STATIC_TEXT;
        if flags & abi::SERVLET_STATIC_LENGTH != 0
            && exchange.output == Mode::Writer
            && !head
            && writer_preserves_length(
                &file
                    .range(store, 0..file.len())
                    .map_err(|e| wasmtime::format_err!("{e:#}"))?,
                exchange.encoding.writer(),
            )
        {
            flags |= abi::SERVLET_STATIC_WRITER_LENGTH;
        }
    }
    Ok(flags)
}

fn writer_preserves_length(bytes: &[u8], encoding: Option<TextEncoding>) -> bool {
    !bytes.starts_with(&UTF8_BOM)
        && match encoding {
            Some(TextEncoding::Utf8) => std::str::from_utf8(bytes).is_ok(),
            Some(TextEncoding::Latin1 | TextEncoding::Ascii) => bytes.is_ascii(),
            _ => false,
        }
}

fn text(
    mut caller: Caller<'_, Host>,
    id: i32,
    template: GuestArray,
) -> wasmtime::Result<Option<GuestArray>> {
    let data = caller.data_mut();
    let Some(file) = data
        .routing
        .web
        .as_ref()
        .and_then(|web| web.static_file(data.resources.file_path(id)?))
    else {
        return Ok(None);
    };
    let content = file
        .range(data.archive.resources(), 0..file.len())
        .map_err(|e| wasmtime::format_err!("{e:#}"))?;
    let bytes = content.strip_prefix(&UTF8_BOM).unwrap_or(&content);
    let text = String::from_utf8_lossy(bytes).into_owned();
    char_array(&mut caller, &template, text.encode_utf16()).map(Some)
}

fn missing_resource(
    web: &Resources,
    exchange: &mut Exchange,
    error_redispatch: bool,
) -> Option<(i32, Option<String>)> {
    if !matches!(
        *exchange.dispatch_method(),
        Method::GET | Method::HEAD | Method::POST
    ) || !error_redispatch && exchange.active_error.is_some()
    {
        return None;
    }
    let view = exchange.included_path().unwrap_or(&exchange.view);
    if web.static_file(&view.mapped).is_some()
        || !view.mapped.ends_with('/') && web.directories.contains(&view.mapped)
    {
        return None;
    }
    let directory = web.directories.contains(&view.mapped)
        || web.directories.contains(view.mapped.trim_end_matches('/'));
    if !directory && exchange.dispatch_type() == abi::DISPATCH_ERROR {
        let status = exchange.missing_error_page()?;
        return Some((i32::from(status.as_u16()), None));
    }
    let status = if exchange.including() && !directory {
        abi::SERVLET_STATIC_INCLUDE_MISSING
    } else {
        i32::from(StatusCode::NOT_FOUND.as_u16())
    };
    Some((status, Some(error::missing_resource(&view.uri))))
}

fn select<'a>(web: &'a Resources, exchange: &mut Exchange) -> Option<(&'a str, &'a File, bool)> {
    let view = exchange.included_path().unwrap_or(&exchange.view);
    let method = exchange.dispatch_method();
    if *method == Method::OPTIONS {
        if !exchange.including() && !exchange.is_committed() {
            exchange
                .headers
                .insert(header::ALLOW, HeaderValue::from_static(ALLOW));
        }
        return None;
    }
    if !matches!(*method, Method::GET | Method::HEAD | Method::POST) {
        if !exchange.including() && !exchange.is_committed() {
            exchange
                .headers
                .insert(header::ALLOW, HeaderValue::from_static(ALLOW));
        }
        exchange.send_error(405, None);
        return None;
    }
    let Some((path, file)) = web
        .files
        .get_key_value(&view.mapped)
        .filter(|(_, file)| file.static_file)
    else {
        if !view.mapped.ends_with('/') && web.directories.contains(&view.mapped) {
            let mut location = format!("/{}/", view.uri.trim_start_matches('/'));
            if let Some(query) = &view.query {
                location.push('?');
                location.push_str(query);
            }
            exchange.redirect(Some(&location), 302, RedirectBody::Empty);
        } else {
            let message = error::missing_resource(&view.uri);
            exchange.send_error(404, Some(message));
        }
        return None;
    };
    Some((path.as_str(), file, *method == Method::HEAD))
}

fn serve_direct(
    file: &File,
    head: bool,
    exchange: &mut Exchange,
    store: &mut abi::resources::Store,
) -> wasmtime::Result<()> {
    if !exchange.including() && !exchange.is_committed() {
        if !exchange.headers.contains_key(header::CONTENT_TYPE)
            && !file.content_type.is_empty()
            && let Ok(value) = HeaderValue::from_str(&file.content_type)
        {
            exchange.headers.insert(header::CONTENT_TYPE, value);
        }
        if exchange.body.is_empty() {
            exchange
                .headers
                .insert(header::CONTENT_LENGTH, HeaderValue::from(file.len()));
        }
    }
    if !head && !file.is_empty() {
        let content = file
            .range(store, 0..file.len())
            .map_err(|e| wasmtime::format_err!("{e:#}"))?;
        exchange.write_bytes(&content);
    }
    Ok(())
}

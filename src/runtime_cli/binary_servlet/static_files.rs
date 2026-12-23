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
        Import::ServletStaticTextChunk.name(),
        text_chunk,
    )?;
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
            let accepted = match part {
                Part::File(range) => {
                    let path = resources
                        .file_path(resource)
                        .context("missing static file path")?;
                    let file = routing
                        .web
                        .as_ref()
                        .and_then(|web| web.static_file(path))
                        .context("missing static file data")?;
                    let bytes = file
                        .range(archive.resources(), range.start + start..range.start + end)
                        .map_err(|e| wasmtime::format_err!("{e:#}"))?;
                    exchange.write_static_bytes(bytes)
                }
                Part::Framing(bytes) => exchange.write_bytes(&bytes[start..end]),
            };
            if !accepted || !flush_pending(caller, token)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

// Older modules use the same bounded output path, without range negotiation.
fn service(mut caller: Caller<'_, Host>, token: i64) -> wasmtime::Result<()> {
    let Host {
        routing,
        exchange,
        resources,
        ..
    } = caller.data_mut();
    if let (Some(web), Some(exchange)) = (routing.web.as_ref(), exchange.as_mut())
        && exchange.token == token
        && let Some((path, file, head)) = select(web, exchange)
    {
        let entry = resources
            .id(path)
            .context("missing static file catalogue entry")?;
        let plan = Plan::full(file.len());
        apply_plan(file, exchange.body.is_empty(), &plan, exchange)?;
        if !head && !file.is_empty() {
            return write_plan(&mut caller, token, entry, &plan);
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
        let plan = Plan::full(file.len());
        apply_plan(file, exchange.body.is_empty(), &plan, exchange)?;
        if !head && !file.is_empty() {
            exchange.output = Mode::Stream;
            let entry = resources
                .id(path)
                .context("missing static file catalogue entry")?;
            write_plan(&mut caller, token, entry, &plan)?;
        } else {
            flush_pending(&mut caller, token)?;
        }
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
            && writer_preserves_length(file, store, exchange.encoding.writer())?
        {
            flags |= abi::SERVLET_STATIC_WRITER_LENGTH;
        }
    }
    Ok(flags)
}

// Keep a potentially incomplete UTF-8 sequence for the next request.
// Malformed sequences and a truncated final character are left for the
// same lossy decoder used by the original whole-file import.
fn text_window(
    file: &File,
    store: &mut abi::resources::Store,
    start: usize,
) -> wasmtime::Result<bytes::Bytes> {
    let end = start.saturating_add(COPY_SIZE).min(file.len());
    let mut bytes = file
        .range(store, start..end)
        .map_err(|e| wasmtime::format_err!("{e:#}"))?;
    if end < file.len() {
        for offset in (bytes.len() - 3..bytes.len()).rev() {
            if bytes[offset] & 0xc0 == 0x80 {
                continue;
            }
            if std::str::from_utf8(&bytes[offset..]).is_err_and(|e| e.error_len().is_none()) {
                bytes.truncate(offset);
            }
            break;
        }
    }
    Ok(bytes)
}

fn writer_preserves_length(
    file: &File,
    store: &mut abi::resources::Store,
    encoding: Option<TextEncoding>,
) -> wasmtime::Result<bool> {
    let utf8 = match encoding {
        Some(TextEncoding::Utf8) => true,
        Some(TextEncoding::Latin1 | TextEncoding::Ascii) => false,
        _ => return Ok(false),
    };
    let mut start = 0;
    while start < file.len() {
        let bytes = text_window(file, store, start)?;
        if (start == 0 && bytes.starts_with(&UTF8_BOM))
            || (!bytes.is_ascii() && (!utf8 || std::str::from_utf8(&bytes).is_err()))
        {
            return Ok(false);
        }
        start += bytes.len();
    }
    Ok(true)
}

fn text_chunk(
    mut caller: Caller<'_, Host>,
    id: i32,
    start: i32,
    template: GuestArray,
) -> wasmtime::Result<(GuestArray, i32)> {
    let data = caller.data_mut();
    let file = data
        .routing
        .web
        .as_ref()
        .and_then(|web| web.static_file(data.resources.file_path(id)?))
        .context("missing static text resource")?;
    let start = usize::try_from(start)?;
    let content = text_window(file, data.archive.resources(), start)?;
    let end = start + content.len();
    let next = if end == file.len() {
        0
    } else {
        i32::try_from(end)?
    };
    let bytes = if start == 0 {
        content.strip_prefix(&UTF8_BOM).unwrap_or(&content)
    } else {
        &content[..]
    };
    let text = String::from_utf8_lossy(bytes);
    Ok((
        char_array(&mut caller, &template, text.encode_utf16())?,
        next,
    ))
}

// Compatibility for modules compiled before chunked writer output.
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
    let text = String::from_utf8_lossy(bytes);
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
            exchange.redirect(Some(&location), 302, RedirectBody::ContextDefault);
        } else {
            let message = error::missing_resource(&view.uri);
            exchange.send_error(404, Some(message));
        }
        return None;
    };
    Some((path.as_str(), file, *method == Method::HEAD))
}

#[cfg(test)]
mod text_tests {
    use super::*;

    #[test]
    fn writer_windows_match_whole_file_decoding() -> wasmtime::Result<()> {
        let mut store = abi::resources::Store::default();
        for tail in [
            "é".as_bytes(),
            "日".as_bytes(),
            "😀".as_bytes(),
            b"\xf0\x90x",
            b"\xe2\x82",
            b"\x80\xff",
        ] {
            for split in 1..=tail.len() {
                let mut bytes = vec![b'x'; COPY_SIZE - split];
                bytes.extend_from_slice(tail);
                if tail != b"\xe2\x82" {
                    bytes.extend_from_slice(b"end");
                }
                let file = File {
                    bytes,
                    content_type: "text/plain".into(),
                    packed: None,
                    static_file: true,
                    modified: None,
                };
                let mut offset = 0;
                let mut text = String::new();
                while offset < file.len() {
                    let chunk = text_window(&file, &mut store, offset)?;
                    assert!((1..=COPY_SIZE).contains(&chunk.len()));
                    text.push_str(&String::from_utf8_lossy(&chunk));
                    offset += chunk.len();
                }
                assert_eq!(text, String::from_utf8_lossy(&file.bytes));
                assert_eq!(
                    writer_preserves_length(&file, &mut store, Some(TextEncoding::Utf8))?,
                    std::str::from_utf8(&file.bytes).is_ok()
                );
                assert!(!writer_preserves_length(
                    &file,
                    &mut store,
                    Some(TextEncoding::Latin1)
                )?);
            }
        }
        Ok(())
    }

    #[test]
    fn writer_length_accounts_for_initial_bom() -> wasmtime::Result<()> {
        let mut store = abi::resources::Store::default();
        let mut file = File {
            bytes: vec![b'a'; COPY_SIZE * 2],
            packed: None,
            content_type: "text/plain".into(),
            static_file: true,
            modified: None,
        };
        assert!(writer_preserves_length(
            &file,
            &mut store,
            Some(TextEncoding::Ascii)
        )?);
        file.bytes.extend(UTF8_BOM);
        assert!(writer_preserves_length(
            &file,
            &mut store,
            Some(TextEncoding::Utf8)
        )?);
        file.bytes[..3].copy_from_slice(&UTF8_BOM);
        assert!(!writer_preserves_length(
            &file,
            &mut store,
            Some(TextEncoding::Utf8)
        )?);
        Ok(())
    }
}

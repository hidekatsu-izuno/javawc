//! IPP/1.1 Print-Job (RFC 8010, 8011) over the WASI HTTP 0.2 outgoing handler.
use super::http::{GuestArray, char_array, string};
use crate::runtime_cli::{http_host::Routing, http_io::GuestBytes};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Uri, body::Bytes};
use javawc::wasm::archive_runtime::{Import, MODULE};
use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};
use wasmtime::{Caller, Linker, Result};
use wasmtime_wasi::runtime;
use wasmtime_wasi_http::{Error, WasiHttpHooks};

struct Printer {
    uri: String,
    endpoint: Uri,
}
// The standalone launcher selects a single host printer before linking.
// Guest environment entries and Java system properties cannot grant access.
static PRINTER: std::sync::OnceLock<Printer> = std::sync::OnceLock::new();

pub(in crate::runtime_cli) fn configure(value: Option<std::ffi::OsString>) -> Result<(), String> {
    let printer = value.and_then(|v| v.into_string().ok())
        .and_then(Printer::parse)
        .ok_or("--ipp-uri requires an ipp:// or ipps:// printer URI")?;
    PRINTER.set(printer).map_err(|_| "specify --ipp-uri only once".into())
}

impl Printer {
    fn parse(uri: String) -> Option<Self> {
        let parsed = uri.parse::<Uri>().ok()?;
        let scheme = match parsed.scheme_str()? {
            "ipp" => "http",
            "ipps" => "https",
            _ => return None,
        };
        let authority = parsed.authority()?;
        if uri.len() > 1023
            || authority.as_str().contains('@')
            || authority.host().is_empty()
            || uri.contains('#')
            || (authority.as_str() != authority.host() && authority.port_u16().is_none())
        {
            return None;
        }
        let port = authority.port_u16().unwrap_or(631);
        let path = parsed.path_and_query().map_or("/", |p| p.as_str());
        let endpoint = format!("{scheme}://{}:{port}{path}", authority.host())
            .parse()
            .ok()?;
        Some(Self { uri, endpoint })
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::IppPrinter.name(),
        move |mut caller: Caller<'_, T>, template: GuestArray| -> Result<Option<GuestArray>> {
            let Some(printer) = PRINTER.get() else {
                return Ok(None);
            };
            let id = next_id();
            let mut request = operation(&printer.uri, id, 11);
            attribute(&mut request, 0x44, "requested-attributes", b"printer-name");
            request.push(3);
            let info = runtime::in_tokio(async {
                tokio::time::timeout(Duration::from_secs(10), submit(printer, id, request))
                    .await
                    .ok()
                    .flatten()
            });
            let Some(reply) = info.filter(|reply| reply.status < 256) else {
                return Ok(None);
            };
            let name = reply.name.as_deref().unwrap_or(&printer.uri);
            Ok(Some(char_array(
                &mut caller,
                &template,
                name.encode_utf16(),
            )?))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::IppSubmit.name(),
        move |mut caller: Caller<'_, T>,
              title: GuestArray,
              mime: GuestArray,
              data: GuestArray,
              copies: i32|
              -> Result<i32> {
            let Some(printer) = PRINTER.get() else {
                return Ok(-1);
            };
            let title = string(&mut caller, &title)?;
            let mime = string(&mut caller, &mime)?;
            let input = GuestBytes::new(&caller, &data, 0, data.len(&caller)? as i32)?;
            let id = next_id();
            let Some(mut packet) = header(&printer.uri, id, &title, &mime, copies) else {
                return Ok(-1);
            };
            input.with_range(&mut caller, 0, input.len(), |bytes| {
                packet.extend_from_slice(bytes)
            })?;
            // Never retain a guest memory borrow across the HTTP await.
            Ok(runtime::in_tokio(async {
                tokio::time::timeout(Duration::from_secs(60), submit(printer, id, packet))
                    .await
                    .ok()
                    .flatten()
                    .map_or(-1, |r| {
                        if r.status >= 256 {
                            r.status
                        } else {
                            i32::from(!r.completed)
                        }
                    })
            }))
        },
    )?;
    Ok(())
}
fn next_id() -> u32 {
    static ID: AtomicU32 = AtomicU32::new(0);
    ID.fetch_add(1, Ordering::Relaxed) % 0x7fff_ffff + 1
}
fn attribute(out: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    out.push(tag);
    for part in [name.as_bytes(), value] {
        out.extend_from_slice(&(part.len() as u16).to_be_bytes());
        out.extend_from_slice(part);
    }
}
fn header(uri: &str, id: u32, title: &str, mime: &str, copies: i32) -> Option<Vec<u8>> {
    if uri.len() > 1023
        || title.len() > 255
        || mime.len() > 255
        || mime.is_empty()
        || !mime.is_ascii()
        || copies < 1
    {
        return None;
    }
    let mut out = operation(uri, id, 2);
    if !title.is_empty() {
        attribute(&mut out, 0x42, "job-name", title.as_bytes());
    }
    attribute(&mut out, 0x49, "document-format", mime.as_bytes());
    if copies != 1 {
        out.push(2);
        attribute(&mut out, 0x21, "copies", &copies.to_be_bytes());
    }
    out.push(3);
    Some(out)
}
fn operation(uri: &str, id: u32, op: u8) -> Vec<u8> {
    let mut out = vec![1, 1, 0, op];
    out.extend_from_slice(&id.to_be_bytes());
    out.push(1);
    attribute(&mut out, 0x47, "attributes-charset", b"utf-8");
    attribute(&mut out, 0x48, "attributes-natural-language", b"en");
    attribute(&mut out, 0x45, "printer-uri", uri.as_bytes());
    out
}
struct Reply {
    status: i32,
    completed: bool,
    name: Option<String>,
}
fn take<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let size = u16::from_be_bytes(bytes.get(..2)?.try_into().ok()?) as usize;
    let (value, tail) = bytes.get(2..)?.split_at_checked(size)?;
    *bytes = tail;
    Some(value)
}
fn parse(bytes: &[u8], id: u32) -> Option<Reply> {
    if bytes.len() < 9 || !matches!(bytes[0], 1 | 2) || bytes[4..8] != id.to_be_bytes() {
        return None;
    }
    let mut reply = Reply {
        status: u16::from_be_bytes([bytes[2], bytes[3]]) as i32,
        name: None,
        completed: false,
    };
    let mut rest = &bytes[8..];
    while let Some((&tag, tail)) = rest.split_first() {
        rest = tail;
        match tag {
            3 => return rest.is_empty().then_some(reply),
            1 | 2 | 4..=10 => continue,
            0..=15 => return None,
            _ => {}
        }
        if tag == 0x7f {
            rest = rest.get(4..)?;
        }
        let key = take(&mut rest)?;
        let value = take(&mut rest)?;
        if tag == 0x42 && key == b"printer-name" {
            reply.name = Some(std::str::from_utf8(value).ok()?.to_owned());
        }
        if tag == 0x23 && key == b"job-state" {
            match i32::from_be_bytes(value.try_into().ok()?) {
                7 | 8 => return None,
                9 => reply.completed = true,
                _ => {}
            }
        }
    }
    None
}
async fn submit(printer: &Printer, id: u32, packet: Vec<u8>) -> Option<Reply> {
    let request = Request::post(&printer.endpoint)
        .header("content-type", "application/ipp")
        .header("accept", "application/ipp")
        .header("content-length", packet.len())
        .body(
            Full::new(Bytes::from(packet))
                .map_err(|never| -> Error { match never {} })
                .boxed_unsync(),
        )
        .ok()?;
    let (response, io) =
        Box::into_pin(Routing::default().send_request(request, None, Box::new(async { Ok(()) })))
            .await
            .ok()?;
    let _driver = runtime::spawn(Box::into_pin(io));
    if !response.status().is_success()
        || !response
            .headers()
            .get("content-type")?
            .to_str()
            .ok()?
            .split(';')
            .next()?
            .trim()
            .eq_ignore_ascii_case("application/ipp")
    {
        return None;
    }
    let bytes = Limited::new(response.into_body(), 1024 * 1024)
        .collect()
        .await
        .ok()?
        .to_bytes();
    parse(&bytes, id)
}

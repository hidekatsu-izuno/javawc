//! W3C baggage wire codec. The guest owns the context, map and callbacks.
use crate::runtime_cli::archive::http::{GuestArray, array, char_array, string};
use unjw::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result, Val};

fn metadata(text: &str) -> bool {
    text.bytes()
        .all(|b| matches!(b, 9 | 32..=126) && !matches!(b, b'"' | b',' | b'\\'))
}

fn encode(key: &str, value: &str, meta: &str, remaining: usize) -> Option<String> {
    if key.trim().is_empty() || !key.bytes().all(|b| matches!(b, 32..=126)) || !metadata(meta) {
        return None;
    }
    let mut out = String::from(key);
    out.push('=');
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"!$&'()*-.:@_~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 15) as usize] as char);
        }
        if out.len() > remaining {
            return None;
        }
    }
    if !meta.is_empty() {
        out.push(';');
        out.push_str(meta);
    }
    (out.len() <= remaining).then_some(out)
}

fn decode(member: &str) -> Option<(&str, String, &str)> {
    let trim = |c| c == ' ' || c == '\t';
    let (key, tail) = member.split_once('=')?;
    let key = key.trim_matches(trim);
    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.;^_`|~".contains(&b))
    {
        return None;
    }
    let (raw, meta) = tail.split_once(';').unwrap_or((tail, ""));
    let meta = meta.trim_matches(trim);
    if !metadata(meta) {
        return None;
    }
    let mut input = raw.trim_matches(trim).bytes();
    let mut bytes = Vec::new();
    while let Some(b) = input.next() {
        match b {
            b'%' => {
                let hi = (input.next()? as char).to_digit(16)?;
                let lo = (input.next()? as char).to_digit(16)?;
                bytes.push((hi * 16 + lo) as u8);
            }
            b'"' | b'\\' => return None,
            33..=126 => bytes.push(b),
            _ => return None,
        }
    }
    Some((key, String::from_utf8_lossy(&bytes).into_owned(), meta))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::BaggageEncode.name(),
        |mut caller: Caller<'_, T>,
         key: GuestArray,
         value: GuestArray,
         meta: GuestArray,
         remaining: i32|
         -> Result<Option<GuestArray>> {
            if !(1..=8192).contains(&remaining)
                || key.len(&caller)? > remaining as u32
                || value.len(&caller)? > remaining as u32
                || meta.len(&caller)? > remaining as u32
            {
                return Ok(None);
            }
            let out = encode(
                &string(&mut caller, &key)?,
                &string(&mut caller, &value)?,
                &string(&mut caller, &meta)?,
                remaining as usize,
            );
            out.map(|s| char_array(&mut caller, &key, s.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::BaggageDecode.name(),
        |mut caller: Caller<'_, T>,
         header: GuestArray,
         template: GuestArray,
         limit: i32|
         -> Result<GuestArray> {
            let mut fields = Vec::new();
            if header.len(&caller)? <= 8192 {
                let input = string(&mut caller, &header)?;
                for (key, value, meta) in input
                    .split(',')
                    .filter_map(decode)
                    .take(limit.clamp(0, 64) as usize)
                {
                    for s in [key, value.as_str(), meta] {
                        fields.push(Val::AnyRef(Some(
                            char_array(&mut caller, &header, s.encode_utf16())?.to_anyref().into(),
                        )));
                    }
                }
            }
            array(&mut caller, &template, &fields)
        },
    )?;
    Ok(())
}

//! Immutable X509CertSelector criteria. Keep the caller's spelling and encoding for
//! getters, and compare the corresponding GeneralName values during selection.
use super::super::super::pkcs12_attribute::oid_bytes;
use super::super::selector::bytes;
use super::*;
mod constraints;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    constraints::link(linker)?;
    linker.func_wrap(
        abi::MODULE,
        Import::CertificateHexDump.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, template: GuestArray| {
            let data = bytes(&mut caller, &input)?;
            let output = hex_dump(&data);
            char_array(&mut caller, &template, output.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorNamesText.name(),
        |mut caller: Caller<'_, T>, current: Handle, path: i32, template: GuestArray| {
            let mut output = String::new();
            if let Names::Valid(entries) = object::<Names, _>(&caller, &current)? {
                for n in entries {
                    use std::fmt::Write;
                    let value = if path != 0 { criterion(n) } else { None };
                    let text = match value.as_ref().unwrap_or(&n.value) {
                        Value::Text(s) => s.clone(),
                        Value::Der(bytes) => hex_dump(bytes),
                    };
                    if path != 0 {
                        let label = match n.kind {
                            1 => "RFC822Name: ",
                            2 => "DNSName: ",
                            4 => "",
                            6 => "URIName: ",
                            7 => "IPAddress: ",
                            8 => "OIDName: ",
                            _ => "",
                        };
                        writeln!(output, "    {label}{text}")?;
                    } else {
                        writeln!(output, "    type {}, name {text}", n.kind)?;
                    }
                }
            }
            char_array(&mut caller, &template, output.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorAddName.name(),
        |mut caller: Caller<'_, T>,
         current: Option<Handle>,
         kind: i32,
         text: Option<GuestArray>,
         encoded: Option<GuestArray>| {
            let value = match (text, encoded) {
                (Some(chars), None) => Value::Text(string(&mut caller, &chars)?),
                (None, Some(array)) => Value::Der(bytes(&mut caller, &array)?),
                _ => return Ok(None),
            };
            let entry = Name {
                kind,
                value,
                other: None,
            };
            if criterion(&entry).is_none() {
                return Ok(None);
            }
            let mut entries = if let Some(handle) = current {
                let Names::Valid(previous) = object::<Names, _>(&caller, &handle)? else {
                    return Ok(None);
                };
                if let Value::Text(text) = &entry.value {
                    if previous.iter().any(|existing| {
                        existing.kind == kind
                            && matches!(&existing.value, Value::Text(v) if v == text)
                    }) {
                        return Ok(Some(handle));
                    }
                }
                previous.clone()
            } else {
                Vec::new()
            };
            entries.push(entry);
            Ok(Some(ExternRef::new(&mut caller, Names::Valid(entries))?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorNameCount.name(),
        |caller: Caller<'_, T>, current: Handle| -> Result<i32> {
            let Names::Valid(entries) = object::<Names, _>(&caller, &current)? else {
                return Ok(0);
            };
            Ok(i32::try_from(entries.len())?)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorMatchNames.name(),
        |mut caller: Caller<'_, T>, current: Handle, extension: Option<GuestArray>, all: i32| {
            let Some(extension) = extension else {
                return Ok(0);
            };
            let encoded = bytes(&mut caller, &extension)?;
            let Ok(names) = names_from_extension(&encoded, 25) else {
                return Ok(0);
            };
            let Names::Valid(entries) = object::<Names, _>(&caller, &current)? else {
                return Ok(0);
            };
            let found = |entry: &Name| {
                criterion(entry).is_some_and(|value| {
                    names
                        .iter()
                        .any(|n| entry.kind == n.kind && equal(entry.kind, &value, &n.value))
                })
            };
            Ok(i32::from(if all != 0 {
                entries.iter().all(found)
            } else {
                entries.iter().any(found)
            }))
        },
    )?;
    Ok(())
}

fn equal(kind: i32, left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Text(a), Value::Text(b)) if matches!(kind, 1 | 2 | 4) => a.eq_ignore_ascii_case(b),
        (Value::Text(a), Value::Text(b)) => a == b,
        (Value::Der(a), Value::Der(b)) => a == b,
        _ => false,
    }
}

fn criterion(entry: &Name) -> Option<Value> {
    match &entry.value {
        Value::Text(text) => {
            match entry.kind {
                1 if !text.is_empty() && !text.ends_with('@') && !text.ends_with("@.") => (),
                2 if text.split('.').all(|part| {
                    part.as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_alphanumeric)
                        && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                }) =>
                {
                    ()
                }
                4 if principal::validate_dn(text) => (),
                6 if !text.contains(char::is_whitespace) && url::Url::parse(text).is_ok() => (),
                7 => {
                    return Some(Value::Text(
                        match text.parse::<std::net::IpAddr>().ok()? {
                            std::net::IpAddr::V4(v) => ip(&v.octets())?,
                            std::net::IpAddr::V6(v) => ip(&v.octets())?,
                        },
                    ));
                }
                8 => return Some(Value::Text(oid(&der(6, &oid_bytes(text)?))?)),
                _ => return None,
            }
            Some(entry.value.clone())
        }
        Value::Der(data) => {
            let mut input = data.as_slice();
            let (tag, content) = cert_path::next_element(&mut input)?;
            if !input.is_empty() {
                return None;
            }
            let (tag, bytes) = match (entry.kind, tag) {
                (0, 0x30) => (0xa0, content),
                (1, 0x16) => (0x81, content),
                (2, 0x16) => (0x82, content),
                (3, 0x16) => (0xa3, content),
                (4, 0x30) => (0xa4, data.as_slice()),
                (5, 0x30) => (0xa5, content),
                (6, 0x16) => (0x86, content),
                (7, 4) => (0x87, content),
                (8, 6) => (0x88, content),
                _ => return None,
            };
            Some(name(tag, bytes, 25).ok()?.value)
        }
    }
}

fn hex_dump(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (i, line) in data.chunks(16).enumerate() {
        write!(out, "{:04X}: ", (i * 16) & 65535).unwrap();
        for j in 0..16 {
            if j == 8 {
                out.push_str("  ");
            }
            if let Some(byte) = line.get(j) {
                write!(out, "{byte:02X} ").unwrap();
            } else {
                out.push_str("   ");
            }
        }
        out.push(' ');
        out.extend(line.iter().map(|&v| {
            if (b' '..=b'z').contains(&v) {
                char::from(v)
            } else {
                '.'
            }
        }));
        out.push('\n');
    }
    out
}

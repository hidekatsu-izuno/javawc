//! Java URI equality and hashing over the raw UTF-16 components.

use wasmtime::{Result, error::Context};

use super::{
    parse,
    resolution::{Fields, PORT},
};

type Part<'a> = Option<&'a [u16]>;

struct Parts<'a> {
    scheme: Part<'a>,
    specific: &'a [u16],
    authority: Part<'a>,
    server: Option<Server<'a>>,
    path: Part<'a>,
    query: Part<'a>,
    fragment: Part<'a>,
}

struct Server<'a> {
    user_info: Part<'a>,
    host: &'a [u16],
    port: i32,
}

impl<'a> Parts<'a> {
    fn from_metadata(fields: &'a Fields<Vec<u16>>) -> Result<Self> {
        use unjw::wasm::archive_runtime::uri as part;
        let field = |index: i32| fields[index as usize].as_deref();
        let server = field(part::HOST)
            .map(|host| {
                let port = fields[PORT].as_deref().context("missing URI port value")?;
                let port = String::from_utf16_lossy(port)
                    .parse::<i32>()
                    .context("invalid URI port value")?;
                Ok::<_, wasmtime::Error>(Server {
                    user_info: field(part::USER_INFO),
                    host,
                    port,
                })
            })
            .transpose()?;
        Ok(Self {
            scheme: field(part::SCHEME),
            specific: field(part::SPECIFIC).context("missing URI scheme-specific part")?,
            authority: field(part::AUTHORITY),
            server,
            path: field(part::PATH),
            query: field(part::QUERY),
            fragment: field(part::FRAGMENT),
        })
    }

    fn from_units(units: &'a [u16]) -> Result<Self> {
        let text = String::from_utf16_lossy(units);
        let parsed = parse(&text).ok().context("invalid stored URI")?;
        let ascii = text.is_ascii();
        // Parsing uses UTF-8 text. Map its slices back to the original UTF-16
        // so comparison and hashing also preserve unpaired surrogate units.
        let raw = |part: &str| {
            let start = part.as_ptr() as usize - text.as_ptr() as usize;
            if ascii {
                &units[start..start + part.len()]
            } else {
                let start = text[..start].encode_utf16().count();
                &units[start..start + part.encode_utf16().count()]
            }
        };
        Ok(Self {
            scheme: parsed.scheme.map(raw),
            specific: raw(parsed.specific),
            authority: parsed.authority.map(raw),
            server: parsed.server.map(|server| Server {
                user_info: server.user_info.map(raw),
                host: raw(server.host),
                port: server.port,
            }),
            path: parsed.path.map(raw),
            query: parsed.query.map(raw),
            fragment: parsed.fragment.map(raw),
        })
    }

    fn matches(&self, other: &Self) -> bool {
        if !same_part(self.scheme, other.scheme, ignore_case)
            || !same_part(self.fragment, other.fragment, equal_raw)
        {
            return false;
        }
        match (self.path, other.path) {
            (None, None) => return equal_raw(self.specific, other.specific),
            (Some(first), Some(second)) if equal_raw(first, second) => {}
            _ => return false,
        }
        if !same_part(self.query, other.query, equal_raw) {
            return false;
        }
        match (&self.server, &other.server) {
            (Some(first), Some(second)) => {
                ignore_case(first.host, second.host)
                    && first.port == second.port
                    && same_part(first.user_info, second.user_info, equal_raw)
            }
            (None, None) => same_part(self.authority, other.authority, equal_raw),
            _ => false,
        }
    }

    fn hash(&self) -> i32 {
        let mut result = hash_case_insensitive(0, self.scheme);
        result = hash_raw(result, self.fragment);
        let Some(path) = self.path else {
            return hash_raw(result, Some(self.specific));
        };
        result = hash_raw(result, Some(path));
        result = hash_raw(result, self.query);
        if let Some(server) = &self.server {
            result = hash_raw(result, server.user_info);
            result = hash_case_insensitive(result, Some(server.host));
            result.wrapping_add(1949i32.wrapping_mul(server.port))
        } else {
            hash_raw(result, self.authority)
        }
    }
}

fn same_part(
    first: Part<'_>,
    second: Part<'_>,
    equal: impl FnOnce(&[u16], &[u16]) -> bool,
) -> bool {
    match (first, second) {
        (Some(first), Some(second)) => equal(first, second),
        (None, None) => true,
        _ => false,
    }
}

fn ascii_lower(unit: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
        unit + 32
    } else {
        unit
    }
}

fn ignore_case(first: &[u16], second: &[u16]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .copied()
            .map(ascii_lower)
            .eq(second.iter().copied().map(ascii_lower))
}

fn normalized(raw: &[u16]) -> impl Iterator<Item = u16> + '_ {
    raw.iter().copied().scan(0, |remaining, mut unit| {
        if *remaining != 0 {
            *remaining -= 1;
            if (u16::from(b'a')..=u16::from(b'f')).contains(&unit) {
                unit -= 32;
            }
        } else if unit == u16::from(b'%') {
            *remaining = 2;
        }
        Some(unit)
    })
}

pub(super) fn equal_raw(first: &[u16], second: &[u16]) -> bool {
    first == second || (first.len() == second.len() && normalized(first).eq(normalized(second)))
}

fn hash_units(initial: i32, units: impl IntoIterator<Item = u16>) -> i32 {
    units.into_iter().fold(initial, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

fn hash_case_insensitive(initial: i32, component: Part<'_>) -> i32 {
    component.map_or(initial, |part| {
        hash_units(initial, part.iter().copied().map(ascii_lower))
    })
}

fn hash_raw(initial: i32, component: Part<'_>) -> i32 {
    component.map_or(initial, |part| {
        initial
            .wrapping_mul(127)
            .wrapping_add(hash_units(0, normalized(part)))
    })
}

pub(super) fn operation(first: &[u16], second: Option<&[u16]>) -> Result<i32> {
    operation_derived(first, None, second, None)
}

pub(super) fn operation_derived(
    first: &[u16],
    first_parts: Option<&Fields<Vec<u16>>>,
    second: Option<&[u16]>,
    second_parts: Option<&Fields<Vec<u16>>>,
) -> Result<i32> {
    let first = if let Some(parts) = first_parts {
        Parts::from_metadata(parts)?
    } else {
        Parts::from_units(first)?
    };
    match (second, second_parts) {
        (_, Some(parts)) => Ok(i32::from(first.matches(&Parts::from_metadata(parts)?))),
        (Some(second), None) => Ok(i32::from(first.matches(&Parts::from_units(second)?))),
        (None, None) => Ok(first.hash()),
    }
}

// Java exposes the signed difference of UTF-16 units, not just its sign.
fn compare_part(a: Part<'_>, b: Part<'_>, insensitive: bool, escapes: bool) -> i32 {
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (a, b) => return i32::from(a.is_some()) - i32::from(b.is_some()),
    };
    let mut digits = 0;
    for (&left, &right) in a.iter().zip(b) {
        let diff = if insensitive || digits > 0 {
            i32::from(ascii_lower(left)) - i32::from(ascii_lower(right))
        } else {
            i32::from(left) - i32::from(right)
        };
        if diff != 0 {
            return diff;
        }
        if escapes && left == u16::from(b'%') {
            digits = 2;
        } else if digits > 0 {
            digits -= 1;
        }
    }
    a.len() as i32 - b.len() as i32
}

pub(super) fn compare(
    first: &[u16],
    first_fields: Option<&Fields<Vec<u16>>>,
    second: &[u16],
    second_fields: Option<&Fields<Vec<u16>>>,
    release: i32,
) -> Result<i32> {
    fn parts<'a>(text: &'a [u16], fields: Option<&'a Fields<Vec<u16>>>) -> Result<Parts<'a>> {
        match fields {
            Some(fields) => Parts::from_metadata(fields),
            None => Parts::from_units(text),
        }
    }
    let a = parts(first, first_fields)?;
    let b = parts(second, second_fields)?;
    let raw = |a, b| compare_part(a, b, false, release >= 17);
    let scheme = compare_part(a.scheme, b.scheme, true, false);
    if scheme != 0 {
        return Ok(scheme);
    }
    let mut diff = match (a.path, b.path) {
        (None, Some(_)) => return Ok(1),
        (Some(_), None) => return Ok(-1),
        (None, None) => raw(Some(a.specific), Some(b.specific)),
        (Some(_), Some(_)) => {
            let mut authority = match (a.server, b.server) {
                (Some(left), Some(right)) => {
                    let mut result = raw(left.user_info, right.user_info);
                    if result == 0 {
                        result = compare_part(Some(left.host), Some(right.host), true, false);
                    }
                    if result == 0 {
                        result = left.port.saturating_sub(right.port);
                    }
                    result
                }
                _ => raw(a.authority, b.authority),
            };
            if authority == 0 {
                authority = raw(a.path, b.path);
            }
            if authority == 0 {
                authority = raw(a.query, b.query);
            }
            authority
        }
    };
    if diff == 0 {
        diff = raw(a.fragment, b.fragment);
    }
    Ok(diff)
}

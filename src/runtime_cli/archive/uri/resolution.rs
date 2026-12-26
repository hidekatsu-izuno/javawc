//! Resolve URI paths while retaining the raw components of derived URIs.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::{borrow::Cow, fmt::Write as _, sync::Arc};

use unjw::wasm::archive_runtime::uri as part;
use wasmtime::{Caller, Linker, Result, Val, error::Context};

use super::super::http::array;
use super::{
    GuestArray, Uri, abi, broad, char_array, construct, decode, parse, path_char, server, units,
    value,
};

pub(super) const PORT: usize = 8;
const COUNT: usize = PORT + 1;
pub(super) type Fields<T> = [Option<T>; COUNT];

struct Hierarchical<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: Cow<'a, str>,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

enum Resolution<'a> {
    Base,
    Child,
    Derived(Hierarchical<'a>),
}

fn normalize(path: &str, has_authority: bool) -> Cow<'_, str> {
    let absolute = path.starts_with('/');
    let mut segments = Vec::new();
    // Only the leading slash denotes the root. Subsequent empty segments
    // are significant, including when followed by "..".
    for segment in path.strip_prefix('/').unwrap_or(path).split_inclusive('/') {
        let terminated = segment.ends_with('/');
        let word = segment.strip_suffix('/').unwrap_or(segment);
        match word {
            "." => {}
            ".." if segments
                .last()
                .is_some_and(|&(previous, _)| previous != "..") =>
            {
                segments.pop();
            }
            _ => segments.push((word, terminated)),
        }
    }
    let mut normalized = String::with_capacity(path.len());
    if absolute {
        normalized.push('/');
    } else if segments
        .first()
        .is_some_and(|&(first, _)| first.contains(':'))
    {
        normalized.push_str("./");
    }
    for (segment, terminated) in segments {
        normalized.push_str(segment);
        if terminated {
            normalized.push('/');
        }
    }
    if (!absolute && normalized.starts_with('/'))
        || (!has_authority && normalized.starts_with("//"))
    {
        normalized.insert_str(0, if absolute { "/." } else { "./" });
    }
    if normalized == path {
        Cow::Borrowed(path)
    } else {
        Cow::Owned(normalized)
    }
}

fn transform<'a>(base: Uri<'a>, child: Option<Uri<'a>>, release: i32) -> Resolution<'a> {
    let Some(child) = child else {
        let Some(path) = base.path else {
            return Resolution::Base;
        };
        let normalized = normalize(path, base.authority.is_some());
        return if matches!(normalized, Cow::Borrowed(_)) {
            Resolution::Base
        } else {
            Resolution::Derived(Hierarchical {
                scheme: base.scheme,
                authority: base.authority,
                path: normalized,
                query: base.query,
                fragment: base.fragment,
            })
        };
    };
    let Some(base_path) = base.path else {
        return Resolution::Child;
    };
    let Some(child_path) = child.path else {
        return Resolution::Child;
    };
    if child.scheme.is_some() {
        return Resolution::Child;
    }
    if child_path.is_empty() && child.authority.is_none() {
        let query = child.query.or(base.query);
        return if child.fragment == base.fragment && query == base.query {
            Resolution::Base
        } else {
            Resolution::Derived(Hierarchical {
                scheme: base.scheme,
                authority: base.authority,
                path: Cow::Borrowed(base_path),
                query,
                fragment: child.fragment,
            })
        };
    }
    let path = if child.authority.is_some() || child_path.starts_with('/') {
        Cow::Borrowed(child_path)
    } else {
        let directory = base_path
            .rfind('/')
            .map_or("", |slash| &base_path[..=slash]);
        let directory = if directory.is_empty()
            && !child_path.is_empty()
            && base.scheme.is_some()
            && release >= 13
        {
            "/"
        } else {
            directory
        };
        let joined = format!("{directory}{child_path}");
        Cow::Owned(normalize(&joined, base.authority.is_some()).into_owned())
    };
    Resolution::Derived(Hierarchical {
        scheme: base.scheme,
        authority: child.authority.or(base.authority),
        path,
        query: child.query,
        fragment: child.fragment,
    })
}

// Redirect filtering and the next resolution use the raw authority. A
// derived URI can display a different spelling, e.g. ":080" becomes ":80".
#[derive(Clone)]
pub(in crate::runtime_cli::archive) enum RedirectView {
    Address,
    ReuseBase,
    Derived(Arc<DerivedUri>),
}

pub(in crate::runtime_cli::archive) struct DerivedUri {
    pub text: String,
    pub fields: Fields<String>,
}

pub(in crate::runtime_cli::archive) fn resolve_http(
    base: &str,
    location: &str,
    release: i32,
) -> Option<(String, RedirectView)> {
    let base_uri = parse(base).ok()?;
    let child = parse(location).ok()?;
    let resolved = transform(base_uri, Some(child), release);
    let uri = match resolved {
        Resolution::Base => return Some((base.to_owned(), RedirectView::ReuseBase)),
        Resolution::Child => return Some((location.to_owned(), RedirectView::Address)),
        Resolution::Derived(uri) => uri,
    };
    let mut address = format!("{}://{}", uri.scheme?, uri.authority?);
    // Java 11 may resolve a relative path against an empty base path
    // without an initial slash. The transport always requires that slash.
    let relative = !uri.path.is_empty() && !uri.path.starts_with('/');
    if relative {
        address.push('/');
    }
    address.push_str(&uri.path);
    if let Some(query) = uri.query {
        address.push('?');
        address.push_str(query);
    }
    if let Some(fragment) = uri.fragment {
        address.push('#');
        address.push_str(fragment);
    }
    // Avoid materializing all nine components for ordinary redirects.
    let needs_view = relative
        || uri
            .authority?
            .rsplit_once(':')
            .is_some_and(|(_, port)| port.is_empty() || (port.starts_with('0') && port.len() > 1));
    let view = if needs_view {
        let (text, fields) = uri.render(release);
        RedirectView::Derived(Arc::new(DerivedUri { text, fields }))
    } else {
        RedirectView::Address
    };
    Some((address, view))
}

pub(in crate::runtime_cli::archive) fn guest_fields<T>(
    caller: &mut Caller<'_, T>,
    chars: &GuestArray,
    witness: &GuestArray,
    fields: &Fields<String>,
) -> Result<GuestArray> {
    let mut metadata = Vec::with_capacity(COUNT);
    for field in fields {
        let value = field
            .as_ref()
            .map(|field| char_array(caller, chars, field.encode_utf16()))
            .transpose()?;
        metadata.push(Val::AnyRef(value.map(Into::into)));
    }
    array(caller, witness, &metadata)
}

fn relativize<'a>(base: Uri<'a>, child: Uri<'a>) -> Resolution<'a> {
    let (Some(base_path), Some(child_path)) = (base.path, child.path) else {
        return Resolution::Child;
    };
    let same_scheme = match (base.scheme, child.scheme) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (a, b) => a == b,
    };
    // Relativization compares the raw authority, not the parsed host and port.
    let same_authority = match (base.authority, child.authority) {
        (Some(a), Some(b)) => {
            a == b
                || value::equal_raw(
                    &a.encode_utf16().collect::<Vec<_>>(),
                    &b.encode_utf16().collect::<Vec<_>>(),
                )
        }
        (a, b) => a == b,
    };
    if !same_scheme || !same_authority {
        return Resolution::Child;
    }
    let base_path = normalize(base_path, base.authority.is_some());
    let child_path = normalize(child_path, child.authority.is_some());
    let Some(prefix) = child_path.get(..base_path.len()) else {
        return Resolution::Child;
    };
    if prefix != base_path
        && !value::equal_raw(
            &prefix.encode_utf16().collect::<Vec<_>>(),
            &base_path.encode_utf16().collect::<Vec<_>>(),
        )
    {
        return Resolution::Child;
    }
    let suffix = &child_path[base_path.len()..];
    if !suffix.is_empty() && !base_path.ends_with('/') && !suffix.starts_with('/') {
        return Resolution::Child;
    }
    // resolve() replaces the last segment of a non-directory base.
    // An empty reference also inherits the base query.
    let clear_query = base.query.is_some() && child.query.is_none();
    let tail = if suffix.is_empty() && !clear_query {
        ""
    } else if base_path.is_empty() {
        if base.authority.is_none() && suffix.starts_with('/') {
            return Resolution::Child;
        }
        if suffix == "/" {
            "./"
        } else {
            suffix.strip_prefix('/').unwrap_or(suffix)
        }
    } else {
        &child_path[base_path.rfind('/').map_or(0, |slash| slash + 1)..]
    };
    let tail = if tail.is_empty() && clear_query {
        if base_path.is_empty() {
            return Resolution::Child;
        }
        "./".to_owned()
    } else if tail.starts_with('/') || super::needs_dot_prefix(tail) {
        format!("./{tail}")
    } else {
        tail.to_owned()
    };
    Resolution::Derived(Hierarchical {
        scheme: None,
        authority: None,
        path: Cow::Owned(tail),
        query: child.query,
        fragment: child.fragment,
    })
}

impl Hierarchical<'_> {
    fn render(&self, release: i32) -> (String, Fields<String>) {
        let server = self.authority.and_then(server);
        let (user, host, port) = server.map_or((None, None, -1), |server| {
            (server.user_info, Some(server.host), server.port)
        });
        let mut specific = String::new();
        if let Some(authority) = self.authority {
            specific.push_str("//");
            if let Some(host) = host {
                if let Some(user) = user {
                    specific.push_str(user);
                    specific.push('@');
                }
                specific.push_str(host);
                if port != -1 {
                    write!(specific, ":{port}").expect("write URI port");
                }
            } else {
                specific.push_str(authority);
            }
        }
        specific.push_str(&self.path);
        if let Some(query) = self.query {
            specific.push('?');
            specific.push_str(query);
        }
        let mut text = self
            .scheme
            .map_or_else(String::new, |scheme| format!("{scheme}:"));
        text.push_str(&specific);
        if let Some(fragment) = self.fragment {
            text.push('#');
            text.push_str(fragment);
        }
        if release == 8 && specific.contains('%') {
            specific = self.legacy_specific(user, host, port);
        }
        let parts = [
            self.scheme.map(str::to_owned),
            Some(specific),
            self.authority.map(str::to_owned),
            user.map(str::to_owned),
            host.map(str::to_owned),
            Some(self.path.to_string()),
            self.query.map(str::to_owned),
            self.fragment.map(str::to_owned),
            Some(port.to_string()),
        ];
        (text, parts)
    }

    fn legacy_specific(&self, user: Option<&str>, host: Option<&str>, port: i32) -> String {
        let mut specific = String::new();
        if let Some(authority) = self.authority {
            specific.push_str("//");
            if let Some(host) = host {
                if let Some(user) = user {
                    construct::quote(&mut specific, &decode(user, false), |byte| {
                        path_char(byte) && !matches!(byte, b'@' | b'/')
                    });
                    specific.push('@');
                }
                specific.push_str(host);
                if port != -1 {
                    write!(specific, ":{port}").expect("write URI port");
                }
            } else {
                construct::quote(&mut specific, &decode(authority, true), |byte| {
                    broad(byte) && byte != b'?'
                });
            }
        }
        construct::quote(&mut specific, &decode(&self.path, false), path_char);
        if let Some(query) = self.query {
            specific.push('?');
            construct::quote(&mut specific, &decode(query, false), broad);
        }
        specific
    }
}

fn slot<T>(caller: &mut Caller<'_, T>, entry: Val) -> Result<Option<GuestArray>> {
    entry
        .anyref()
        .flatten()
        .map(|value| {
            value
                .rooted_array(&mut *caller)?
                .context("URI metadata must contain character arrays")
        })
        .transpose()
}

pub(super) fn read_metadata<T>(
    caller: &mut Caller<'_, T>,
    metadata: Option<GuestArray>,
) -> Result<Option<Fields<Vec<u16>>>> {
    let Some(metadata) = metadata else {
        return Ok(None);
    };
    let entries: Vec<_> = crate::runtime_cli::archive::object::rooted_elems(&metadata, &mut *caller)?;
    wasmtime::ensure!(entries.len() == COUNT, "invalid URI metadata layout");
    let mut fields = [const { None }; COUNT];
    for (field, stored) in fields.iter_mut().zip(entries) {
        *field = slot(caller, stored)?
            .map(|chars| units(caller, &chars))
            .transpose()?;
    }
    Ok(Some(fields))
}

fn parse_metadata<'a>(text: &'a str, metadata: Option<&'a Fields<String>>) -> Result<Uri<'a>> {
    if let Some(metadata) = metadata {
        let field = |index: i32| metadata[index as usize].as_deref();
        let authority = field(part::AUTHORITY);
        return Ok(Uri {
            scheme: field(part::SCHEME),
            specific: field(part::SPECIFIC).context("missing URI metadata")?,
            authority,
            server: authority.and_then(server),
            path: field(part::PATH),
            query: field(part::QUERY),
            fragment: field(part::FRAGMENT),
        });
    }
    parse(text).ok().context("invalid stored URI")
}

pub(in crate::runtime_cli::archive) fn request_address<T>(
    caller: &mut Caller<'_, T>,
    text: GuestArray,
    metadata: Option<GuestArray>,
) -> Result<GuestArray> {
    let Some(fields) = read_metadata(caller, metadata)? else {
        return Ok(text);
    };
    let (Some(scheme), Some(authority), Some(path)) = (
        &fields[part::SCHEME as usize],
        &fields[part::AUTHORITY as usize],
        &fields[part::PATH as usize],
    ) else {
        return Ok(text);
    };
    // Preserve the authority used by URI.resolve for subsequent redirects.
    // The displayed port may lack leading zeros. Older JDKs can also join
    // a relative path directly to the authority in the displayed URI.
    let relative = !path.is_empty() && path[0] != u16::from(b'/');
    let mut address = Vec::new();
    address.extend(scheme);
    address.extend("://".encode_utf16());
    address.extend(authority);
    if relative {
        address.push(u16::from(b'/'));
    }
    address.extend(path);
    for (component, delimiter) in [(part::QUERY, b'?'), (part::FRAGMENT, b'#')] {
        if let Some(value) = &fields[component as usize] {
            address.push(u16::from(delimiter));
            address.extend(value);
        }
    }
    char_array(caller, &text, address)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    use abi::Import;
    for (import, relative) in [(Import::UriTransform, false), (Import::UriRelativize, true)] {
        linker.func_wrap(
            abi::MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  base: GuestArray,
                  base_fields: Option<GuestArray>,
                  child: Option<GuestArray>,
                  child_fields: Option<GuestArray>,
                  release: i32,
                  witness: GuestArray| {
                let base_text = super::read(&mut caller, &base)?;
                let metadata = |fields: Option<Fields<Vec<u16>>>| {
                    fields.map(|fields| {
                        fields.map(|field| field.map(|units| String::from_utf16_lossy(&units)))
                    })
                };
                let base_fields = metadata(read_metadata(&mut caller, base_fields)?);
                let base_uri = parse_metadata(&base_text, base_fields.as_ref())?;
                let child_text = child
                    .map(|text| super::read(&mut caller, &text))
                    .transpose()?;
                let child_fields = metadata(read_metadata(&mut caller, child_fields)?);
                let child_uri = child_text
                    .as_deref()
                    .map(|text| parse_metadata(text, child_fields.as_ref()))
                    .transpose()?;
                let result = if relative {
                    relativize(base_uri, child_uri.context("missing URI to relativize")?)
                } else {
                    transform(base_uri, child_uri, release)
                };
                match result {
                    Resolution::Base => Ok((part::REUSE_BASE, None, None)),
                    Resolution::Child => Ok((part::REUSE_CHILD, None, None)),
                    Resolution::Derived(uri) => {
                        let (text, fields) = uri.render(release);
                        let text = char_array(&mut caller, &base, text.encode_utf16())?;
                        let metadata = guest_fields(&mut caller, &base, &witness, &fields)?;
                        Ok((part::DERIVED, Some(text), Some(metadata)))
                    }
                }
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::UriCompare.name(),
        |mut caller: Caller<'_, T>,
         first: GuestArray,
         first_parts: Option<GuestArray>,
         second: GuestArray,
         second_parts: Option<GuestArray>,
         release: i32| {
            let first = units(&mut caller, &first)?;
            let second = units(&mut caller, &second)?;
            let first_parts = read_metadata(&mut caller, first_parts)?;
            let second_parts = read_metadata(&mut caller, second_parts)?;
            value::compare(
                &first,
                first_parts.as_ref(),
                &second,
                second_parts.as_ref(),
                release,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::UriDerivedValue.name(),
        |mut caller: Caller<'_, T>,
         first: GuestArray,
         first_parts: Option<GuestArray>,
         second: Option<GuestArray>,
         second_parts: Option<GuestArray>| {
            let first = units(&mut caller, &first)?;
            let first_parts = read_metadata(&mut caller, first_parts)?;
            let second = second.map(|array| units(&mut caller, &array)).transpose()?;
            let second_parts = read_metadata(&mut caller, second_parts)?;
            value::operation_derived(
                &first,
                first_parts.as_ref(),
                second.as_deref(),
                second_parts.as_ref(),
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::UriDerivedComponent.name(),
        |mut caller: Caller<'_, T>, metadata: GuestArray, component: i32, decoded: i32| {
            let index = usize::try_from(component).context("invalid URI component")?;
            let entry = metadata
                .elems(&mut caller)?
                .nth(index)
                .context("invalid URI metadata field")?;
            let raw = slot(&mut caller, entry)?;
            let Some(raw) = raw else {
                return Ok(None);
            };
            if decoded == 0 {
                return Ok(Some(raw));
            }
            let text = super::read(&mut caller, &raw)?;
            let value = super::decode_component(&text, component, decoded);
            char_array(&mut caller, &raw, value.encode_utf16()).map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::UriDerivedPort.name(),
        |mut caller: Caller<'_, T>, metadata: GuestArray| {
            let entry = metadata
                .elems(&mut caller)?
                .nth(PORT)
                .context("missing URI metadata port")?;
            let port = slot(&mut caller, entry)?.context("missing URI port value")?;
            super::read(&mut caller, &port)?
                .parse::<i32>()
                .context("invalid URI port value")
        },
    )?;
    Ok(())
}

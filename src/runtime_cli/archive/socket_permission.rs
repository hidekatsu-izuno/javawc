//! Network permission descriptions only. Permission checks must not issue DNS
//! requests or grant the guest any new network capabilities.
mod url;

use super::{
    http::{GuestArray, char_array, units},
    property_permission::action_mask,
};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

type Handle = Rooted<ExternRef>;
const ACTIONS: &[(&[u8], i32)] = &[
    (b"connect", 1),
    (b"listen", 2),
    (b"accept", 4),
    (b"resolve", 8),
];
const RESOLVE: i32 = 8;

struct Grant {
    host: String,
    range: (u32, u32),
    actions: i32,
}
fn ports(input: &str) -> Option<(u32, u32)> {
    match input {
        "" | "*" => Some((0, 65535)),
        _ => {
            if let Some((a, b)) = input.split_once('-') {
                let lo = if a.is_empty() { 0 } else { a.parse().ok()? };
                let hi = if b.is_empty() { 65535 } else { b.parse().ok()? };
                (lo <= hi).then_some((lo, hi))
            } else {
                let port = input.parse().ok()?;
                Some((port, port))
            }
        }
    }
}
impl Grant {
    fn parse(name: &str, actions: i32) -> Option<Self> {
        if actions <= 0 {
            return None;
        }
        let (host, port) = if let Some(address) = name.strip_prefix('[') {
            let (ip, tail) = address.split_once(']')?;
            (
                ip,
                if tail.is_empty() {
                    ""
                } else {
                    tail.strip_prefix(':')?
                },
            )
        } else {
            name.split_once(':').unwrap_or((name, ""))
        };
        if host != "*" && host.strip_prefix("*.").unwrap_or(host).contains('*') {
            return None;
        }
        let host = host
            .parse::<std::net::IpAddr>()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| host.to_ascii_lowercase());
        Some(Self {
            host,
            range: ports(port)?,
            actions: actions | RESOLVE,
        })
    }
    fn implies(&self, other: &Self) -> bool {
        if self.actions & other.actions != other.actions {
            return false;
        }
        if other.actions != RESOLVE
            && (self.range.0 > other.range.0 || self.range.1 < other.range.1)
        {
            return false;
        }
        self.host == "*"
            || self.host == other.host
            || self.host.strip_prefix("*.").is_some_and(|suffix| {
                other
                    .host
                    .strip_suffix(suffix)
                    .is_some_and(|s| s.ends_with('.'))
            })
    }
}
fn grant<'a, T>(caller: &'a Caller<'_, T>, h: &Handle) -> Result<&'a Grant> {
    h.data(caller)?
        .and_then(|v| v.downcast_ref())
        .context("invalid SocketPermission")
}
pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    url::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::SocketPermissionOpen.name(),
        |mut caller: Caller<'_, T>, name: GuestArray, actions: GuestArray| {
            let name_text = String::from_utf16_lossy(&units(&mut caller, &name)?);
            let normalized = if name_text.is_empty() {
                "localhost".into()
            } else if name_text.parse::<std::net::Ipv6Addr>().is_ok() {
                format!("[{name_text}]")
            } else {
                name_text
            };
            let mask = action_mask(&units(&mut caller, &actions)?, ACTIONS, true);
            let Some(rule) = Grant::parse(&normalized, mask) else {
                return Ok((None, name, actions, 0));
            };
            let hash = rule
                .host
                .encode_utf16()
                .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)));
            let canonical = ACTIONS
                .iter()
                .filter(|(_, bit)| rule.actions & bit != 0)
                .map(|(word, _)| std::str::from_utf8(word).unwrap())
                .collect::<Vec<_>>()
                .join(",");
            Ok((
                Some(ExternRef::new(&mut caller, rule)?),
                char_array(&mut caller, &name, normalized.encode_utf16())?,
                char_array(&mut caller, &actions, canonical.encode_utf16())?,
                hash,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SocketPermissionImplies.name(),
        |caller: Caller<'_, T>, a: Handle, b: Handle, equal: i32| {
            let left = grant(&caller, &a)?;
            let right = grant(&caller, &b)?;
            Ok(i32::from(
                left.implies(right) && (equal == 0 || right.implies(left)),
            ))
        },
    )?;
    Ok(())
}

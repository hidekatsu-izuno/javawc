//! Principal requirements in a JAAS PrivateCredentialPermission.
use super::http::{GuestArray, char_array, units};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

type Handle = Rooted<ExternRef>;
const SPACE: u16 = b' ' as u16;
const QUOTE: u16 = b'"' as u16;
const STAR: &[u16] = &[b'*' as u16];

// Keep UTF-16 code units so names with unpaired surrogates cannot compare
// equal through lossy conversion. The first part is the credential class.
struct Requirements(Vec<Vec<u16>>);
impl Requirements {
    fn parse(input: &[u16]) -> Option<Self> {
        let mut words = input.split(|&u| u == SPACE);
        let credential = words.next()?;
        if credential.is_empty() {
            return None;
        }
        let mut parts = vec![credential.to_vec()];
        while let Some(principal) = words.next() {
            if principal.is_empty() {
                return None;
            }
            let first = words.next()?.strip_prefix(&[QUOTE])?;
            let mut name = first.to_vec();
            while name.last() != Some(&QUOTE) {
                name.push(SPACE);
                name.extend_from_slice(words.next()?);
            }
            name.pop();
            if principal == STAR && name != STAR {
                return None;
            }
            parts.push(principal.to_vec());
            parts.push(name);
        }
        (parts.len() >= 3).then_some(Self(parts))
    }
    fn implies(&self, other: &Self) -> bool {
        let matches = |a: &[u16], b: &[u16]| a == STAR || a == b;
        matches(&self.0[0], &other.0[0])
            && self.0[1..].chunks_exact(2).all(|required| {
                other.0[1..].chunks_exact(2).any(|actual| {
                    matches(&required[0], &actual[0]) && matches(&required[1], &actual[1])
                })
            })
    }
}
fn requirements<'a, T>(caller: &'a Caller<'_, T>, h: &Handle) -> Result<&'a Requirements> {
    h.data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("expected a private credential permission")
}
pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CredentialPermissionOpen.name(),
        |mut caller: Caller<'_, T>, input: GuestArray| {
            let Some(rule) = Requirements::parse(&units(&mut caller, &input)?) else {
                return Ok((None, 0));
            };
            let count = i32::try_from(rule.0.len() / 2)?;
            Ok((Some(ExternRef::new(&mut caller, rule)?), count))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CredentialPermissionPart.name(),
        |mut caller: Caller<'_, T>, handle: Handle, index: i32, template: GuestArray| {
            let part = requirements(&caller, &handle)?
                .0
                .get(usize::try_from(index)?)
                .context("invalid credential permission part")?
                .clone();
            char_array(&mut caller, &template, part)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CredentialPermissionImplies.name(),
        |caller: Caller<'_, T>, a: Handle, b: Handle, equal: i32| {
            let left = requirements(&caller, &a)?;
            let right = requirements(&caller, &b)?;
            Ok(i32::from(
                left.implies(right) && (equal == 0 || right.implies(left)),
            ))
        },
    )?;
    Ok(())
}

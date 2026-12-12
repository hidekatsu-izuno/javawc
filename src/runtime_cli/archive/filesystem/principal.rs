//! Resolve names inside the guest filesystem, without consulting host NSS.
use super::super::integer_parse;
use super::*;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::FilePrincipalLookup.name(),
        move |mut caller: Caller<'_, T>, chars: GuestArray, group: i32, release: i32| {
            let name = units(&mut caller, &chars)?;
            let path = if group == 0 {
                "/etc/passwd"
            } else {
                "/etc/group"
            };
            let path = path.encode_utf16().collect::<Vec<_>>();
            let state = runtime(caller.data_mut());
            let db = read_bytes(state, &path, release);
            let id = db
                .as_deref()
                .ok()
                .and_then(|bytes| find_id(bytes, &String::from_utf16(&name).ok()?))
                .or_else(|| integer_parse::parse(&name, 10, release, false).map(|id| id as i32));
            Ok(match id {
                Some(id) => (id, 1),
                None => {
                    let disclose = release < 25
                        || state
                            .properties
                            .get("jdk.includeInExceptions")
                            .is_some_and(|value| {
                                value
                                    .split(',')
                                    .any(|part| part.trim().eq_ignore_ascii_case("userInfo"))
                            });
                    (i32::from(disclose), 0)
                }
            })
        },
    )?;
    Ok(())
}

fn accounts(db: &[u8]) -> impl Iterator<Item = (&[u8], i32)> {
    db.split(|&b| b == b'\n').filter_map(|line| {
        let mut fields = line.split(|&b| b == b':');
        let name = fields.next()?;
        if name.is_empty() || name.starts_with(b"#") {
            return None;
        }
        let id = std::str::from_utf8(fields.nth(1)?)
            .ok()?
            .parse::<u32>()
            .ok()?;
        (id != u32::MAX).then_some((name, id as i32))
    })
}

fn find_id(db: &[u8], name: &str) -> Option<i32> {
    accounts(db).find_map(|(key, id)| (key == name.as_bytes()).then_some(id))
}

pub(super) fn principal_name(runtime: &Runtime, id: u32, group: bool, release: i32) -> String {
    let path = if group { "/etc/group" } else { "/etc/passwd" };
    let path = path.encode_utf16().collect::<Vec<_>>();
    if let Ok(db) = read_bytes(runtime, &path, release)
        && let Some((name, _)) = accounts(&db).find(|&(_, candidate)| candidate == id as i32)
    {
        return String::from_utf8_lossy(name).into_owned();
    }
    (id as i32).to_string()
}

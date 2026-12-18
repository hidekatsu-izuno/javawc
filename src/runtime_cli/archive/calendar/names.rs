//! Resolve a locale once per call and keep borrowed labels until the guest
//! has populated its own mutable map.
use super::*;
use wasmtime::ArrayRef;

struct Entries {
    map: bool,
    labels: Vec<(i32, &'static str)>,
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CalendarNames.name(),
        |mut caller: Caller<'_, T>,
         calendar: Handle,
         field: i32,
         style: i32,
         location: Rooted<StructRef>,
         release: i32,
         map: i32|
         -> Result<(Option<Handle>, i32)> {
            let kind = match state(&caller, &calendar)?.lock().unwrap().kind {
                abi::builder::BUDDHIST => 1,
                abi::builder::JAPANESE => 2,
                _ => 0,
            };
            let (parts, _) = locale::decimal_symbols_locale(&mut caller, &location, release)?;
            let key = format!("{kind}:{field}:{style}");
            let Some(row) =
                locale::calendar_names(release, parts.each_ref().map(String::as_str), &key)?
            else {
                return Ok((None, 0));
            };
            let (single, reverse) = row.split_once(';').context("invalid calendar names")?;
            let labels = if map != 0 {
                let Some(labels) = reverse.strip_prefix('+') else {
                    return Ok((None, 0));
                };
                labels
            } else {
                single
            };
            let mut entries = Vec::new();
            for item in labels.split_terminator('|') {
                let (value, name) = item.split_once(':').context("invalid calendar label")?;
                if !name.is_empty() {
                    entries.push((value.parse()?, name));
                }
            }
            let len = entries.len() as i32;
            Ok((
                Some(ExternRef::new(
                    &mut caller,
                    Entries {
                        map: map != 0,
                        labels: entries,
                    },
                )?),
                len,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CalendarNameEntry.name(),
        |mut caller: Caller<'_, T>, entries: Handle, index: i32, template: Rooted<ArrayRef>| {
            let table = entries
                .data(&caller)?
                .and_then(|data| data.downcast_ref::<Entries>())
                .context("invalid calendar names handle")?;
            let &(value, name) = if table.map {
                table
                    .labels
                    .get(index as usize)
                    .context("invalid calendar name index")?
            } else {
                let Some(item) = table.labels.iter().find(|(n, _)| *n == index) else {
                    return Ok((None, 0));
                };
                item
            };
            let array =
                super::super::http::char_array(&mut caller, &template, name.encode_utf16())?;
            Ok((Some(array), value))
        },
    )?;
    Ok(())
}

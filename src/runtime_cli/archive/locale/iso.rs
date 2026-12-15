//! Locale ISO 639 and ISO 3166 tables. Each record ends with a newline.
use super::{Array, Import, Object, abi, char_array, units};
use wasmtime::{Caller, Linker, Result};

const LANGUAGES: &[u8] = include_bytes!("../../../runtime_data/locale-iso-languages.txt");
const COUNTRIES: &[u8] = include_bytes!("../../../runtime_data/locale-iso-countries.txt");
const FORMER: &[u8] = include_bytes!("../../../runtime_data/locale-iso-former.txt");

fn lookup(code: &[u16], country: bool, release: i32) -> Option<&'static [u8]> {
    let [a, b] = *code else { return None };
    let key = [u8::try_from(a).ok()?, u8::try_from(b).ok()?];
    if country && release == 8 && key == *b"AN" {
        return Some(b"ANT");
    }
    let table = if country { COUNTRIES } else { LANGUAGES };
    let records = table.as_chunks::<6>().0;
    let index = records.binary_search_by(|row| row[..2].cmp(&key)).ok()?;
    Some(&records[index][2..5])
}

fn codes(kind: i32, release: i32) -> Result<Vec<Vec<u16>>> {
    let (table, width, range) = match kind {
        0 => (COUNTRIES, 6, 0..2),
        1 => (COUNTRIES, 6, 2..5),
        2 => (FORMER, 5, 0..4),
        3 => (LANGUAGES, 6, 0..2),
        _ => wasmtime::bail!("invalid locale ISO code type"),
    };
    let mut values: Vec<Vec<u16>> = table
        .chunks_exact(width)
        .map(|row| row[range.clone()].iter().copied().map(u16::from).collect())
        .collect();
    if kind == 0 && release == 8 {
        let an: Vec<_> = "AN".encode_utf16().collect();
        let pos = values.partition_point(|code| code < &an);
        values.insert(pos, an);
    }
    Ok(values)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleIsoCodes.name(),
        |mut caller: Caller<'_, T>,
         kind: i32,
         release: i32,
         chars: Array,
         array: Array,
         string: Object| {
            super::super::command_line::strings(
                &mut caller,
                chars,
                array,
                string,
                codes(kind, release)?,
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleIsoThree.name(),
        |mut caller: Caller<'_, T>, input: Array, country: i32, release: i32| {
            let code = units(&mut caller, &input)?;
            lookup(&code, country != 0, release)
                .map(|iso| char_array(&mut caller, &input, iso.iter().copied().map(u16::from)))
                .transpose()
        },
    )?;
    Ok(())
}

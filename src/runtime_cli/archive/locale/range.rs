//! java.util.Locale.LanguageRange, independent of the Servlet container parser.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

type Equivalents = HashMap<&'static str, &'static str>;
fn table(data: &'static str) -> Equivalents {
    data.lines()
        .map(|row| row.split_once(' ').unwrap())
        .collect()
}
static JDK8: LazyLock<Equivalents> = LazyLock::new(|| {
    table(include_str!(
        "../../../runtime_data/locale-equivalents-8.txt"
    ))
});
static JDK21: LazyLock<Equivalents> = LazyLock::new(|| {
    table(include_str!(
        "../../../runtime_data/locale-equivalents-21.txt"
    ))
});
static JDK25: LazyLock<Equivalents> = LazyLock::new(|| {
    table(include_str!(
        "../../../runtime_data/locale-equivalents-25.txt"
    ))
});

fn valid(range: &str) -> bool {
    range.split('-').enumerate().all(|(index, part)| {
        part == "*"
            || (1..=8).contains(&part.len())
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || index != 0 && b.is_ascii_digit())
    })
}

fn weight_text(weight: f64, release: i32) -> String {
    abi::floating_text_for_release(weight.to_bits() as i64, true, release as u16)
}

fn normalize<T>(
    mut caller: Caller<'_, T>,
    input: Array,
    weight: f64,
    release: i32,
) -> Result<(Array, i32)> {
    let range = String::from_utf16_lossy(&units(&mut caller, &input)?).to_lowercase();
    // Java's comparisons intentionally allow a NaN constructor argument.
    let (text, error) = if weight < 0.0 || weight > 1.0 {
        (format!("weight={}", weight_text(weight, release)), 1)
    } else if !valid(&range) {
        (format!("range={range}"), 1)
    } else {
        (range, 0)
    };
    Ok((char_array(&mut caller, &input, text.encode_utf16())?, error))
}

fn region(range: &str, aliases: &Equivalents) -> Option<String> {
    let mut offset = 0;
    for part in range.split('-') {
        if offset != 0 {
            if part.len() == 1 {
                break;
            }
            let end = offset + part.len();
            if let Some(replacement) = aliases.get(&range[offset - 1..end]) {
                return Some(format!(
                    "{}{}{}",
                    &range[..offset - 1],
                    replacement,
                    &range[end..]
                ));
            }
        }
        offset += part.len() + 1;
    }
    None
}

fn expand(
    range: &str,
    aliases: &Equivalents,
    legacy: Option<&mut HashMap<&'static str, String>>,
) -> Vec<String> {
    let mut extra = Vec::new();
    if let Some(other) = region(range, aliases) {
        extra.push(other);
    }
    let mut prefix = range;
    loop {
        if let Some((&key, names)) = aliases.get_key_value(prefix) {
            let suffix = &range[prefix.len()..];
            // OpenJDK 8 rewrites the shared array of multi-valued aliases
            // on each expansion. Keep only its accumulated suffix and scope
            // the state to one Java runtime. Single aliases stay immutable.
            let suffix = if let Some(history) = legacy
                && names.contains(' ')
            {
                let prior = history.entry(key).or_default();
                prior.push_str(suffix);
                prior.as_str()
            } else {
                suffix
            };
            for name in names.split_ascii_whitespace() {
                let other = format!("{name}{suffix}");
                let variant = region(&other, aliases);
                extra.push(other);
                extra.extend(variant);
            }
            break;
        }
        let Some((shorter, _)) = prefix.rsplit_once('-') else {
            break;
        };
        prefix = shorter;
    }
    extra
}

fn parse(
    input: &str,
    release: i32,
    runtime: &mut Runtime,
) -> std::result::Result<Vec<(String, f64)>, String> {
    // The 11.0.29 and 17.0.17 updates use the same registry as 25.0.2.
    let aliases = match release {
        8 => &*JDK8,
        21 => &*JDK21,
        _ => &*JDK25,
    };
    let input = input.replace(' ', "").to_lowercase();
    let input = input.strip_prefix("accept-language:").unwrap_or(&input);
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    let trimmed = input.trim_end_matches(',');
    if trimmed.is_empty() && !input.is_empty() {
        return Ok(result);
    }
    for member in trimmed.split(',') {
        let (range, weight) = if let Some((name, raw)) = member.split_once(";q=") {
            let text = raw.trim_matches(|c: char| c <= ' ');
            let bits = unjw::java::floating::parse(text, true)
                .ok_or_else(|| format!("weight=\"{raw}\" for language range \"{name}\""))?;
            let weight = f64::from_bits(bits);
            if weight < 0.0 || weight > 1.0 {
                return Err(format!(
                    "weight={} for language range \"{name}\". It must be between 0.0 and 1.0.",
                    weight_text(weight, release)
                ));
            }
            (name, weight)
        } else {
            (member, 1.0)
        };
        if !seen.insert(range.to_owned()) {
            continue;
        }
        if !valid(range) {
            return Err(format!("range={range}"));
        }
        result.push((range.to_owned(), weight));
        // OpenJDK inserts each additional equivalent immediately after the original.
        let legacy = (release == 8).then_some(&mut runtime.legacy_range_suffixes);
        let mut extra = expand(range, aliases, legacy);
        extra.retain(|name| seen.insert(name.clone()));
        result.extend(extra.into_iter().rev().map(|name| (name, weight)));
    }
    result.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(result)
}

fn priority_list<T>(
    mut caller: Caller<'_, T>,
    input: Array,
    range: Object,
    string: Object,
    array: Array,
    release: i32,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<(Array, Option<Array>)> {
    let text = String::from_utf16_lossy(&units(&mut caller, &input)?);
    let entries = match parse(&text, release, runtime(caller.data_mut())) {
        Ok(entries) => entries,
        Err(message) => {
            return Ok((
                array,
                Some(char_array(&mut caller, &input, message.encode_utf16())?),
            ));
        }
    };
    let range = allocator(&mut caller, &range)?;
    let string = allocator(&mut caller, &string)?;
    let mut values = Vec::with_capacity(entries.len());
    for (name, weight) in entries {
        let text = java_string(&mut caller, &string, &input, name.encode_utf16().collect())?;
        let entry = PayloadAllocator::allocate(
            &mut caller,
            &range,
            &[text, Val::F64(weight.to_bits()), Val::I32(0)],
        )?;
        values.push(Val::AnyRef(Some(entry.to_anyref().into())));
    }
    let ty = array.ty(&caller)?;
    let template = ArrayRefPre::new(&mut caller, ty);
    Ok((ArrayRef::new_fixed(&mut caller, &template, &values)?, None))
}

// Retain the original keys in the guest. A user-supplied Map may observe
// get() calls, and only the longest matching key should be read for each range.
fn equivalent_keys<T>(
    mut caller: Caller<'_, T>,
    keys: Array,
    ranges: Array,
    indices: Array,
) -> Result<()> {
    let mut by_name = HashMap::new();
    for i in 0..keys.len(&caller)? {
        let key = keys.get(&mut caller, i)?;
        let text = read_string(&mut caller, key)?;
        by_name.insert(String::from_utf16_lossy(&text).to_lowercase(), i as i32);
    }
    for i in 0..ranges.len(&caller)? {
        let entry = ranges
            .get(&mut caller, i)?
            .unwrap_anyref()
            .context("missing language range")?
            .rooted_struct(&mut caller)?
            .context("invalid language range")?;
        let name = entry.payload_field(&mut caller, 0)?;
        let text = String::from_utf16_lossy(&read_string(&mut caller, name)?);
        let mut prefix = text.as_str();
        let index = loop {
            if let Some(index) = by_name.get(prefix) {
                break *index;
            }
            let Some((shorter, _)) = prefix.rsplit_once('-') else {
                break -1;
            };
            prefix = shorter;
        };
        indices.set(&mut caller, i, Val::I32(index))?;
    }
    Ok(())
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(abi::MODULE, Import::LocaleRangeNew.name(), normalize::<T>)?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleRangeKeys.name(),
        equivalent_keys::<T>,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleRangeParse.name(),
        move |caller: Caller<'_, T>,
              input: Array,
              range: Object,
              string: Object,
              array: Array,
              release: i32| {
            priority_list(caller, input, range, string, array, release, runtime)
        },
    )?;
    Ok(())
}

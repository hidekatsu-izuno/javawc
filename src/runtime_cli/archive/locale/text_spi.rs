//! Locale selection shared by the six java.text service types.
use super::*;
use std::{collections::HashSet, sync::OnceLock};

fn providers(runtime: &Runtime) -> impl Iterator<Item = &str> {
    runtime
        .properties
        .get("java.locale.providers")
        .into_iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
}

// JRE compatibility locales present in the combined inventory but absent
// from the CLDR FormatData language tags.
pub(super) fn cldr_format(row: &str) -> bool {
    !matches!(
        row,
        "sr||BA|" | "sr||CS|" | "zh||SG|" | "ja||JP|JP" | "th||TH|TH"
    )
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    for import in [Import::AvailableLocales, Import::TextFormatLocales] {
        linker.func_wrap(
            abi::MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  locale: Object,
                  string: Object,
                  chars: Array,
                  array: Array,
                  release: i32| {
                let rt = runtime(caller.data_mut());
                let mut cldr = false;
                let mut compat = false;
                let mut spi = false;
                for p in providers(rt) {
                    cldr |= p.eq_ignore_ascii_case("CLDR");
                    spi |= p.eq_ignore_ascii_case("SPI");
                    compat |= release < 23
                        && (p.eq_ignore_ascii_case("COMPAT") || p.eq_ignore_ascii_case("JRE"));
                }
                if release > 8 && !cldr && (spi || compat) {
                    return break_locales(caller, locale, string, chars, array, release);
                }
                // Before JDK 23 only the per-service lists always included JRE locales.
                let cldr_only = import == Import::AvailableLocales
                    && (9..23).contains(&release)
                    && cldr
                    && !compat;
                available_locales(caller, locale, string, chars, array, release, cldr_only)
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::TextSpiEnabled.name(),
        move |mut caller: Caller<'_, T>| {
            i32::from(providers(runtime(caller.data_mut())).any(|s| s.eq_ignore_ascii_case("SPI")))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextSpiCandidates.name(),
        move |mut caller: Caller<'_, T>,
              locale: Object,
              string: Object,
              chars: Array,
              array: Array,
              release: i32,
              format: i32| {
            let requested = read_locale(&mut caller, &locale)?;
            let candidates = lookup(runtime(caller.data_mut()), requested, release, format != 0)?;
            allocate_locales(
                caller,
                locale,
                string,
                chars,
                array,
                candidates.into_iter().map(Ok),
            )
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::TextSpiMerge.name(), merge::<T>)?;
    Ok(())
}

fn supported(release: i32, cldr: bool) -> Result<&'static HashSet<Locale>> {
    static DATA: [OnceLock<HashSet<Locale>>; 10] = [const { OnceLock::new() }; 10];
    let index = super::super::string_case::release_index(release)? * 2 + usize::from(cldr);
    let (rows, sep) = if cldr {
        (available_locales_data(release)?, '|')
    } else {
        (break_locales_data(release)?, '\t')
    };
    Ok(DATA[index].get_or_init(|| {
        rows.lines()
            .filter(|row| !cldr || cldr_format(row))
            .map(|row| {
                Locale::from_components(
                    row.split(sep)
                        .collect::<Vec<_>>()
                        .try_into()
                        .expect("locale data"),
                )
            })
            .collect()
    }))
}

fn lookup(
    runtime: &Runtime,
    mut requested: Locale,
    release: i32,
    format: bool,
) -> Result<Vec<Locale>> {
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut enabled = false;
    for name in providers(runtime) {
        if name.eq_ignore_ascii_case("SPI") {
            enabled = true;
            continue;
        }
        let cldr = name.eq_ignore_ascii_case("CLDR");
        // CLDR supplies neither BreakIterator nor Collator. COMPAT was removed in JDK 23.
        if (cldr && format)
            || (release < 23
                && (name.eq_ignore_ascii_case("COMPAT") || name.eq_ignore_ascii_case("JRE")))
        {
            let set = supported(release, cldr)?;
            if enabled {
                after.push(set)
            } else {
                before.push(set)
            }
        }
    }
    if !enabled {
        return Ok(Vec::new());
    }
    if let Some(region) = region_override(&requested, release) {
        requested.country = region.encode_utf16().collect();
    }
    requested.extensions = None;
    let mut result = Vec::new();
    // An exact built-in match takes precedence over an SPI match on a parent.
    for candidate in std::iter::once(requested.clone()).chain(requested.candidates(false)) {
        if result.contains(&candidate) {
            continue;
        }
        if before.iter().any(|set| set.contains(&candidate)) {
            break;
        }
        let last = after.iter().any(|set| set.contains(&candidate));
        result.push(candidate);
        if last {
            break;
        }
    }
    Ok(result)
}

fn merge<T>(
    mut caller: Caller<'_, T>,
    base: Array,
    extra: Array,
    locale: Object,
    string: Object,
    chars: Array,
) -> Result<Array> {
    if extra.len(&caller)? == 0 {
        return Ok(base);
    }
    let mut seen = HashSet::new();
    let mut additions = Vec::new();
    for (array, provider) in [(base, false), (extra, true)] {
        for i in 0..array.len(&caller)? {
            let val = array.get(&mut caller, i)?;
            let obj = val
                .unwrap_anyref()
                .context("null provider locale")?
                .unwrap_struct(&caller)?;
            let mut item = read_locale(&mut caller, &obj)?;
            if provider {
                item.extensions = item.compatibility_extensions();
            }
            if !provider {
                seen.insert(item);
            } else if seen.insert(item.clone()) {
                additions.push(item);
            }
        }
    }
    if additions.is_empty() {
        return Ok(base);
    }
    let extended = has_extension_slot(&mut caller, &locale)?;
    let locale = allocator(&mut caller, &locale)?;
    let string = allocator(&mut caller, &string)?;
    let mut values = Vec::new();
    for i in 0..base.len(&caller)? {
        values.push(base.get(&mut caller, i)?);
    }
    for item in additions {
        let fields = field_values(&mut caller, &string, &chars, item, extended)?;
        let instance = PayloadAllocator::allocate(&mut caller, &locale, &fields)?;
        values.push(Val::AnyRef(Some(instance.to_anyref())));
    }
    let ty = base.ty(&caller)?;
    let pre = ArrayRefPre::new(&mut caller, ty);
    ArrayRef::new_fixed(&mut caller, &pre, &values)
}

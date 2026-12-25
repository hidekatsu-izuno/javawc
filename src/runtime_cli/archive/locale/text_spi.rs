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
    linker.func_wrap(
        abi::MODULE,
        Import::JstlFormattingLocale.name(),
        move |mut caller: Caller<'_, T>,
              locale: Object,
              string: Object,
              chars: Array,
              inventory: Option<Array>,
              release: i32|
              -> Result<Option<Object>> {
            let requested = read_locale(&mut caller, &locale)?;
            let mut best = None;
            if let Some(array) = inventory {
                // An application SPI may add locales to a single service.
                for index in 0..array.len(&caller)? {
                    let candidate = array
                        .get(&mut caller, index)?
                        .unwrap_anyref()
                        .context("null formatting locale")?
                        .unwrap_rooted_struct(&mut caller)?;
                    if consider(&requested, read_locale(&mut caller, &candidate)?, &mut best) {
                        return Ok(Some(locale));
                    }
                }
            } else {
                let mut cldr = false;
                let mut other = false;
                for p in providers(runtime(caller.data_mut())) {
                    cldr |= p.eq_ignore_ascii_case("CLDR");
                    other |= p.eq_ignore_ascii_case("SPI")
                        || (release < 23
                            && (p.eq_ignore_ascii_case("COMPAT") || p.eq_ignore_ascii_case("JRE")));
                }
                let compat = release > 8 && !cldr && other;
                let index = language_index(release, compat)?;
                let language = String::from_utf16_lossy(&requested.language);
                let sep = if compat { '\t' } else { '|' };
                let mut fallback = None;
                for &row in index.get(language.as_str()).into_iter().flatten() {
                    let mut fields = row.split(sep);
                    let parts = [
                        language.as_str(),
                        fields.next().unwrap(),
                        fields.next().unwrap(),
                        fields.next().unwrap(),
                    ];
                    let [_, script, country, variant] = parts;
                    let same_country = country.encode_utf16().eq(requested.country.iter().copied());
                    if same_country
                        && script.encode_utf16().eq(requested.script.iter().copied())
                        && variant.encode_utf16().eq(requested.variant.iter().copied())
                        && requested.extensions == requested.compatibility_extensions()
                    {
                        return Ok(Some(locale));
                    }
                    if (!requested.variant.is_empty() && variant.is_empty() && same_country)
                        || (country.is_empty() && fallback.is_none())
                    {
                        fallback = Some(parts);
                    }
                }
                best = fallback.map(Locale::from_components);
            }
            let Some(item) = best else { return Ok(None) };
            let extended = has_extension_slot(&mut caller, &locale)?;
            let locale = allocator(&mut caller, &locale)?;
            let string = allocator(&mut caller, &string)?;
            let fields = field_values(&mut caller, &string, &chars, item, extended)?;
            Ok(Some(PayloadAllocator::allocate(
                &mut caller,
                &locale,
                &fields,
            )?))
        },
    )?;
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
                .unwrap_rooted_struct(&mut caller)?;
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
        values.push(base.get(&caller, i)?);
    }
    Val::ensure_all_rooted(&mut caller, &mut values)?;
    for item in additions {
        let fields = field_values(&mut caller, &string, &chars, item, extended)?;
        let instance = PayloadAllocator::allocate(&mut caller, &locale, &fields)?;
        values.push(Val::AnyRef(Some(instance.to_anyref().into())));
    }
    let ty = base.ty(&caller)?;
    let pre = ArrayRefPre::new(&mut caller, ty);
    ArrayRef::new_fixed(&mut caller, &pre, &values)
}

// Keep references into the JDK inventory. No duplicated strings or Java
// Locale arrays are needed for the common case without a service provider.
type LanguageIndex = std::collections::HashMap<&'static str, Vec<&'static str>>;
fn language_index(release: i32, compat: bool) -> Result<&'static LanguageIndex> {
    static INDEX: [OnceLock<LanguageIndex>; 10] = [const { OnceLock::new() }; 10];
    let key = super::super::string_case::release_index(release)? * 2 + usize::from(compat);
    let (rows, separator) = if compat {
        (break_locales_data(release)?, '\t')
    } else {
        (available_locales_data(release)?, '|')
    };
    Ok(INDEX[key].get_or_init(|| {
        let mut index = LanguageIndex::new();
        for row in rows.lines() {
            let (language, rest) = row.split_once(separator).expect("locale language");
            index.entry(language).or_default().push(rest);
        }
        index
    }))
}

fn consider(requested: &Locale, candidate: Locale, best: &mut Option<Locale>) -> bool {
    if candidate == *requested {
        return true;
    }
    if candidate.language == requested.language
        && ((!requested.variant.is_empty()
            && candidate.variant.is_empty()
            && candidate.country == requested.country)
            || (candidate.country.is_empty() && best.is_none()))
    {
        *best = Some(candidate);
    }
    false
}

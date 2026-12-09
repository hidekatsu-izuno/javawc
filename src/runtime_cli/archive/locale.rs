use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val, error::Context,
};

use super::{
    Runtime,
    http::{char_array, units},
    object::{Payload, PayloadAllocator},
};

type Characters = Vec<u16>;
type Array = Rooted<ArrayRef>;
type Object = Rooted<StructRef>;

const UNDERSCORE: u16 = b'_' as u16;

#[derive(Clone, Default, Eq, PartialEq)]
struct Locale {
    language: Characters,
    script: Characters,
    country: Characters,
    variant: Characters,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleInitialize.name(),
        move |mut caller: Caller<'_, T>,
              target: Object,
              string: Object,
              chars: Array,
              language: Option<Array>,
              country: Option<Array>,
              variant: Option<Array>,
              default: i32,
              release: i32|
              -> Result<()> {
            let runtime = runtime(caller.data_mut());
            let old_language_codes = release <= 11
                || runtime
                    .properties
                    .get("java.locale.useOldISOCodes")
                    .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            let locale = match default {
                1 => default_locale(runtime),
                2 => {
                    let [language, script, country, variant] = default_format_locale(runtime, true)
                        .map(|part| part.encode_utf16().collect());
                    Locale {
                        language,
                        script,
                        country,
                        variant,
                    }
                }
                _ => Locale {
                    language: optional_chars(&mut caller, language)?,
                    country: optional_chars(&mut caller, country)?,
                    variant: optional_chars(&mut caller, variant)?,
                    ..Locale::default()
                },
            };
            let locale = locale.normalized(old_language_codes);
            let string = allocator(&mut caller, &string)?;
            for (index, text) in locale.fields().into_iter().enumerate() {
                let value = java_string(&mut caller, &string, &chars, text)?;
                target.set_payload_field(&mut caller, index, value)?;
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleText.name(),
        |mut caller: Caller<'_, T>, locale: Object, chars: Array| {
            let locale = read_locale(&mut caller, &locale)?;
            char_array(&mut caller, &chars, locale.legacy_text())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleHash.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32| -> Result<i32> {
            let locale = read_locale(&mut caller, &locale)?;
            if release <= 21 {
                return Ok(locale.fields().into_iter().fold(0_i32, |hash, text| {
                    hash.wrapping_mul(31)
                        .wrapping_add(text.into_iter().fold(0_i32, hash_unit))
                }));
            }
            let base = [locale.language, locale.script, locale.country]
                .into_iter()
                .flatten()
                .map(lowercase);
            Ok(base.chain(locale.variant).fold(0_i32, hash_unit))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::BundleCandidates.name(),
        |mut caller: Caller<'_, T>, base: Array, locale: Object, string: Object, array: Array| {
            let name = units(&mut caller, &base)?;
            let parts = read_locale(&mut caller, &locale)?;
            let string = allocator(&mut caller, &string)?;
            let locale = allocator(&mut caller, &locale)?;
            let mut values = Vec::new();
            // The least specific bundle is loaded first so children can retain their parent.
            for parts in parts.candidates().into_iter().rev() {
                let primary = parts.bundle_name(&name);
                values.push(java_string(&mut caller, &string, &base, primary)?);
                let alias = if let Some(alternate) = alternate_language(&parts.language) {
                    let mut alternate_parts = parts.clone();
                    alternate_parts.language = alternate.encode_utf16().collect();
                    java_string(
                        &mut caller,
                        &string,
                        &base,
                        alternate_parts.bundle_name(&name),
                    )?
                } else {
                    Val::AnyRef(None)
                };
                values.push(alias);
                let fields = parts
                    .fields()
                    .into_iter()
                    .map(|text| java_string(&mut caller, &string, &base, text))
                    .collect::<Result<Vec<_>>>()?;
                let instance = PayloadAllocator::allocate(&mut caller, &locale, &fields)?;
                values.push(Val::AnyRef(Some(instance.to_anyref())));
            }
            let ty = array.ty(&caller)?;
            let array = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &array, &values)
        },
    )?;
    Ok(())
}

fn hash_unit(hash: i32, unit: u16) -> i32 {
    hash.wrapping_mul(31).wrapping_add(i32::from(unit))
}

pub(super) fn break_locales<T>(
    caller: Caller<'_, T>,
    locale: Object,
    string: Object,
    chars: Array,
    array: Array,
    release: i32,
) -> Result<Array> {
    const DATA: [&str; 5] = [
        include_str!("../../runtime_data/break-iterator/locales-8.tsv"),
        include_str!("../../runtime_data/break-iterator/locales-11.tsv"),
        include_str!("../../runtime_data/break-iterator/locales-17.tsv"),
        include_str!("../../runtime_data/break-iterator/locales-21.tsv"),
        include_str!("../../runtime_data/break-iterator/locales-25.tsv"),
    ];
    let rows = DATA[super::string_case::release_index(release)?]
        .lines()
        .map(|row| row.split('\t'));
    locale_array(caller, locale, string, chars, array, rows)
}

pub(super) fn locale_array<'a, T>(
    mut caller: Caller<'_, T>,
    locale: Object,
    string: Object,
    chars: Array,
    array: Array,
    rows: impl IntoIterator<Item = impl Iterator<Item = &'a str>>,
) -> Result<Array> {
    let locale = allocator(&mut caller, &locale)?;
    let string = allocator(&mut caller, &string)?;
    let mut values = Vec::new();
    for row in rows {
        let fields = row
            .map(|part| java_string(&mut caller, &string, &chars, part.encode_utf16().collect()))
            .collect::<Result<Vec<_>>>()?;
        let instance = PayloadAllocator::allocate(&mut caller, &locale, &fields)?;
        values.push(Val::AnyRef(Some(instance.to_anyref())));
    }
    let ty = array.ty(&caller)?;
    let array = ArrayRefPre::new(&mut caller, ty);
    ArrayRef::new_fixed(&mut caller, &array, &values)
}

fn default_locale(runtime: &Runtime) -> Locale {
    let property = |name: &str, fallback: &str| {
        runtime
            .properties
            .get(name)
            .map_or(fallback.encode_utf16().collect(), |value| {
                value.encode_utf16().collect()
            })
    };
    let legacy = runtime.properties.get("user.region");
    let (region, variant) = legacy.map_or(("", ""), |value| {
        value.split_once('_').unwrap_or((value.as_str(), ""))
    });
    Locale {
        language: property("user.language", "en"),
        script: property("user.script", ""),
        country: if legacy.is_some() {
            region.encode_utf16().collect()
        } else {
            property("user.country", "")
        },
        variant: if legacy.is_some() {
            variant.encode_utf16().collect()
        } else {
            property("user.variant", "")
        },
    }
}

pub(super) fn default_format_locale(runtime: &Runtime, category: bool) -> [String; 4] {
    let fields = default_locale(runtime).fields();
    std::array::from_fn(|index| {
        let properties = [
            "user.language.format",
            "user.script.format",
            "user.country.format",
            "user.variant.format",
        ];
        if category && let Some(value) = runtime.properties.get(properties[index]) {
            return value.clone();
        }
        String::from_utf16_lossy(&fields[index])
    })
}

fn allocator<T>(caller: &mut Caller<'_, T>, template: &Object) -> Result<PayloadAllocator> {
    let ty = template.ty(&*caller)?;
    Ok(PayloadAllocator::new(caller, ty))
}

pub(super) fn java_string<T>(
    caller: &mut Caller<'_, T>,
    string: &PayloadAllocator,
    chars: &Array,
    text: Characters,
) -> Result<Val> {
    let chars = char_array(caller, chars, text)?;
    let payload = Val::AnyRef(Some(chars.to_anyref()));
    let string = PayloadAllocator::allocate(caller, string, &[payload])?;
    Ok(Val::AnyRef(Some(string.to_anyref())))
}

fn optional_chars<T>(caller: &mut Caller<'_, T>, array: Option<Array>) -> Result<Characters> {
    array
        .as_ref()
        .map(|array| units(caller, array))
        .transpose()
        .map(Option::unwrap_or_default)
}

fn read_locale<T>(caller: &mut Caller<'_, T>, locale: &Object) -> Result<Locale> {
    Ok(Locale {
        language: component(caller, locale, 0)?,
        script: component(caller, locale, 1)?,
        country: component(caller, locale, 2)?,
        variant: component(caller, locale, 3)?,
    })
}

fn component<T>(caller: &mut Caller<'_, T>, locale: &Object, index: usize) -> Result<Characters> {
    let field = locale.payload_field(&mut *caller, index)?;
    let string = field
        .anyref()
        .flatten()
        .context("missing locale component")?
        .as_struct(&*caller)?
        .context("locale component must be a String")?;
    let field = string.payload_field(&mut *caller, 0)?;
    let chars = field
        .anyref()
        .flatten()
        .context("missing locale text")?
        .as_array(&*caller)?
        .context("locale component must contain a char array")?;
    units(caller, &chars)
}

pub(super) fn language<T>(caller: &mut Caller<'_, T>, locale: &Object) -> Result<String> {
    Ok(String::from_utf16_lossy(&component(caller, locale, 0)?))
}

pub(super) fn decimal_locale<T>(
    caller: &mut Caller<'_, T>,
    locale: &Object,
) -> Result<[String; 4]> {
    let locale = read_locale(caller, locale)?;
    Ok(locale.fields().map(|part| String::from_utf16_lossy(&part)))
}

impl Locale {
    fn fields(self) -> [Characters; 4] {
        [self.language, self.script, self.country, self.variant]
    }

    fn normalized(mut self, old_language_codes: bool) -> Self {
        self.language
            .iter_mut()
            .for_each(|unit| *unit = lowercase(*unit));
        if let Some(alternate) = alternate_language(&self.language)
            && matches!(alternate, "iw" | "in" | "ji") == old_language_codes
        {
            self.language = alternate.encode_utf16().collect();
        }
        self.country
            .iter_mut()
            .for_each(|unit| *unit = uppercase(*unit));
        if let Some((first, rest)) = self.script.split_first_mut() {
            *first = uppercase(*first);
            rest.iter_mut().for_each(|unit| *unit = lowercase(*unit));
        }
        self
    }

    fn legacy_text(self) -> Characters {
        let has_language = !self.language.is_empty();
        let has_country = !self.country.is_empty();
        let mut result = self.language;
        if has_country || has_language && (!self.variant.is_empty() || !self.script.is_empty()) {
            result.push(UNDERSCORE);
            result.extend(self.country);
        }
        if has_language || has_country {
            if !self.variant.is_empty() {
                result.push(UNDERSCORE);
                result.extend(self.variant);
            }
            if !self.script.is_empty() {
                result.extend([UNDERSCORE, b'#' as u16]);
                result.extend(self.script);
            }
        }
        result
    }

    fn bundle_name(&self, base: &[u16]) -> Characters {
        let mut name = base.to_vec();
        if self.language.is_empty()
            && self.country.is_empty()
            && self.variant.is_empty()
            && self.script.is_empty()
        {
            return name;
        }
        name.push(UNDERSCORE);
        name.extend(&self.language);
        if !self.script.is_empty() {
            name.push(UNDERSCORE);
            name.extend(&self.script);
        }
        if !self.country.is_empty() || !self.variant.is_empty() {
            name.push(UNDERSCORE);
            name.extend(&self.country);
        }
        if !self.variant.is_empty() {
            name.push(UNDERSCORE);
            name.extend(&self.variant);
        }
        name
    }

    fn candidates(mut self) -> Vec<Self> {
        let mut language = String::from_utf16_lossy(&self.language);
        let country = String::from_utf16_lossy(&self.country);
        let variant = String::from_utf16_lossy(&self.variant);
        let nynorsk = language == "nn" || language == "no" && country == "NO" && variant == "NY";
        let bokmal = !nynorsk && matches!(language.as_str(), "nb" | "no");
        if nynorsk && language == "no" {
            self.language = "nn".encode_utf16().collect();
            self.variant.clear();
            language = "nn".into();
        } else if bokmal {
            self.language = "nb".encode_utf16().collect();
        }
        if language == "zh" && self.script.is_empty() {
            let script = match country.as_str() {
                "CN" | "SG" => "Hans",
                "HK" | "MO" | "TW" => "Hant",
                _ => "",
            };
            self.script = script.encode_utf16().collect();
        }
        let mut candidates = Vec::new();
        if !self.script.is_empty() {
            Self::region_candidates(&self, &mut candidates);
            self.script.clear();
            if language == "zh" && self.country.is_empty() {
                // With an explicit script but no region, the scriptless fallback has a region.
                let script = &candidates.last().expect("script candidate").script;
                let region = match String::from_utf16_lossy(script).as_str() {
                    "Hans" => "CN",
                    "Hant" => "TW",
                    _ => "",
                };
                self.country = region.encode_utf16().collect();
            }
        }
        Self::region_candidates(&self, &mut candidates);
        if bokmal {
            let preferred = if language == "no" { "no" } else { "nb" };
            let alternate = if preferred == "no" { "nb" } else { "no" };
            candidates = candidates
                .into_iter()
                .flat_map(|mut part| {
                    part.language = preferred.encode_utf16().collect();
                    let mut other = part.clone();
                    other.language = alternate.encode_utf16().collect();
                    [part, other]
                })
                .collect();
        } else if nynorsk {
            for (country, variant) in [("NO", "NY"), ("NO", ""), ("", "")] {
                candidates.push(Self {
                    language: "no".encode_utf16().collect(),
                    country: country.encode_utf16().collect(),
                    variant: variant.encode_utf16().collect(),
                    ..Self::default()
                });
            }
        }
        candidates.push(Self::default());
        candidates
    }

    fn region_candidates(base: &Self, candidates: &mut Vec<Self>) {
        let mut candidate = base.clone();
        while !candidate.variant.is_empty() {
            candidates.push(candidate.clone());
            let prefix = candidate
                .variant
                .iter()
                .rposition(|&unit| unit == UNDERSCORE)
                .unwrap_or(0);
            candidate.variant.truncate(prefix);
        }
        if !candidate.country.is_empty() {
            candidates.push(candidate.clone());
            candidate.country.clear();
        }
        if !candidate.language.is_empty() || !candidate.script.is_empty() {
            candidates.push(candidate);
        }
    }
}

fn uppercase(unit: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

fn lowercase(unit: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
        unit + 32
    } else {
        unit
    }
}

fn alternate_language(language: &[u16]) -> Option<&'static str> {
    match language {
        [105, 119] => Some("he"),
        [104, 101] => Some("iw"),
        [106, 105] => Some("yi"),
        [121, 105] => Some("ji"),
        [105, 110] => Some("id"),
        [105, 100] => Some("in"),
        _ => None,
    }
}

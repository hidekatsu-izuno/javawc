//! Mutable Locale.Builder state owned by the Java object's externref.
use super::{
    Array, Import, Locale, Object, Runtime, abi, char_array, language_tag as tag,
    old_language_codes, read_locale, read_string, write_locale,
};
use unjw::wasm::archive_runtime::locale_builder::*;
use std::collections::BTreeMap;
use wasmtime::{Caller, ExternRef, Linker, Result, Val, error::Context};

use crate::runtime_cli::archive::Handle;
type Syntax = std::result::Result<(), (usize, Vec<u16>)>;

#[derive(Default)]
struct Builder {
    base: Locale,
    extensions: BTreeMap<u8, String>,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleBuilderNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Builder::default()),
    )?;
    linker.func_wrap(abi::MODULE, Import::LocaleBuilderUpdate.name(), update::<T>)?;
    linker.func_wrap(
        abi::MODULE,
        Import::LocaleBuilderBuild.name(),
        move |mut caller: Caller<'_, T>,
              handle: Handle,
              target: Object,
              string: Object,
              chars: Array,
              release: i32| {
            let old = old_language_codes(runtime(caller.data_mut()), release);
            let builder = crate::runtime_cli::archive::host_ref::<Builder, _>(&caller, &handle, "missing Locale.Builder state")?;
            let locale =
                tag::finish(builder.base.clone(), builder.extensions.clone()).normalized(old);
            write_locale(&mut caller, target, string, &chars, locale)
        },
    )?;
    Ok(())
}

fn update<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    op: i32,
    key: i32,
    first: Option<Object>,
    second: Option<Object>,
    chars: Array,
) -> Result<(Option<Array>, i32)> {
    wasmtime::ensure!(
        (LANGUAGE..=CLEAR_EXTENSIONS).contains(&op),
        "unknown Locale.Builder operation"
    );
    let (locale, input, value) = if op == LOCALE {
        let source = read_locale(&mut caller, &first.context("missing source locale")?)?;
        (Some(source), Vec::new(), None)
    } else {
        let mut text =
            |object: Object| read_string(&mut caller, Val::AnyRef(Some(object.to_anyref().into())));
        (
            None,
            first.map(&mut text).transpose()?.unwrap_or_default(),
            second.map(text).transpose()?,
        )
    };
    let state = handle
        .data_mut(&mut caller)?
        .and_then(|value| value.downcast_mut::<Builder>())
        .context("missing Locale.Builder state")?;
    let result = if let Some(source) = locale {
        state.copy_from(source)
    } else {
        state.change(op, key as u16, &input, value.as_deref())
    };
    match result {
        Ok(()) => Ok((None, -1)),
        Err((index, message)) => Ok((
            Some(char_array(&mut caller, &chars, message)?),
            index as i32,
        )),
    }
}

fn invalid(kind: &str, units: &[u16], index: usize) -> Syntax {
    Err((
        index,
        format!("Ill-formed {kind}: ")
            .encode_utf16()
            .chain(units.iter().copied())
            .collect(),
    ))
}

fn bad_part(value: &str, separator: char, valid: impl Fn(&str) -> bool) -> Option<(usize, &str)> {
    let mut index = 0;
    for part in value.split(separator) {
        if !valid(part) {
            return Some((index, part));
        }
        index += part.len() + 1;
    }
    None
}

impl Builder {
    fn copy_from(&mut self, mut source: Locale) -> Syntax {
        let mut replacement = Self::default();
        let language = String::from_utf16_lossy(&source.language);
        let country = String::from_utf16_lossy(&source.country);
        let variant = String::from_utf16_lossy(&source.variant);
        if source.extensions.is_some() && source.extensions == source.compatibility_extensions() {
            source.variant.clear();
        } else if source.script.is_empty()
            && source.extensions.is_none()
            && (language.as_ref(), country.as_ref(), variant.as_ref()) == ("no", "NO", "NY")
        {
            source.language = "nn".encode_utf16().collect();
            source.variant.clear();
        }
        for (op, field) in [
            (LANGUAGE, &source.language),
            (SCRIPT, &source.script),
            (REGION, &source.country),
        ] {
            replacement.change(op, 0, field, None)?;
        }
        if !source.variant.is_empty()
            && let Some((index, _)) = bad_part(
                &String::from_utf16_lossy(&source.variant),
                '_',
                tag::is_variant,
            )
        {
            return invalid("variant", &source.variant, index);
        }
        replacement.base.variant = source.variant;
        let extensions = source.extensions.as_deref();
        let mut mask = super::extension_keys(extensions);
        while mask != 0 {
            let key = char::from_digit(mask.trailing_zeros(), 36).unwrap();
            if let Some(value) = super::extension_value(extensions, &key.to_string()) {
                replacement.extensions.insert(key as u8, value.to_owned());
            }
            mask &= mask - 1;
        }
        *self = replacement;
        Ok(())
    }

    fn change(&mut self, op: i32, key: u16, input: &[u16], value: Option<&[u16]>) -> Syntax {
        let text = String::from_utf16_lossy(input);
        match op {
            LANGUAGE | REGION | SCRIPT => {
                let (field, name, valid) = match op {
                    LANGUAGE => (&mut self.base.language, "language", tag::is_language(&text)),
                    REGION => (&mut self.base.country, "region", tag::is_region(&text)),
                    _ => (&mut self.base.script, "script", tag::is_script(&text)),
                };
                if !text.is_empty() && !valid {
                    return invalid(name, input, 0);
                }
                *field = input.to_vec();
            }
            VARIANT => {
                let variant = text.replace('-', "_");
                if !variant.is_empty()
                    && let Some((index, _)) = bad_part(&variant, '_', tag::is_variant)
                {
                    return invalid("variant", input, index);
                }
                self.base.variant = variant.encode_utf16().collect();
            }
            TAG => {
                tag::case_fold(input)?;
                (self.base, self.extensions) = tag::parse_parts(&text);
            }
            EXTENSION => {
                if !u8::try_from(key).is_ok_and(|k| k.is_ascii_alphanumeric()) {
                    return invalid("extension key", &[key], 0);
                }
                let key = (key as u8).to_ascii_lowercase();
                if text.is_empty() {
                    self.extensions.remove(&key);
                    return Ok(());
                }
                let mut data = text.replace('_', "-");
                let min = if key == b'x' { 1 } else { 2 };
                if let Some((index, _)) = bad_part(&data, '-', |s| tag::valid(s, min)) {
                    let part = input[index..]
                        .split(|&ch| ch == 45 || ch == 95)
                        .next()
                        .unwrap_or_default();
                    return invalid("extension value", part, index);
                }
                if key != b'x' {
                    data.make_ascii_lowercase();
                }
                if key == b'u' {
                    data = tag::unicode_extension(
                        &data.split('-').map(str::to_owned).collect::<Vec<_>>(),
                    );
                }
                self.extensions.insert(key, data);
            }
            ADD | REMOVE | KEYWORD => self.unicode(op, input, &text, value)?,
            CLEAR => *self = Self::default(),
            CLEAR_EXTENSIONS => self.extensions.clear(),
            _ => unreachable!(),
        }
        Ok(())
    }

    fn unicode(&mut self, op: i32, input: &[u16], text: &str, value: Option<&[u16]>) -> Syntax {
        let key = text.to_ascii_lowercase();
        let existing = self.extensions.get(&b'u').map_or("", String::as_str);
        let mut parts: Vec<String> = existing
            .split('-')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if op == KEYWORD {
            if key.len() != 2 || !tag::valid(&key, 2) {
                return invalid("Unicode locale keyword key", input, 0);
            }
            if let Some(start) = parts.iter().position(|s| s == &key) {
                let count = parts[start + 1..]
                    .iter()
                    .take_while(|s| s.len() != 2)
                    .count();
                parts.drain(start..start + 1 + count);
            }
            if let Some(value) = value {
                // OpenJDK normalizes separators for validation but stores the original type.
                let original = String::from_utf16_lossy(value);
                let kind = original.replace('_', "-");
                if !kind.is_empty()
                    && let Some((index, _)) = bad_part(&kind, '-', |s| tag::valid(s, 3))
                {
                    return invalid("Unicode locale keyword type", value, index);
                }
                parts.push(key);
                parts.extend(
                    original
                        .split('-')
                        .filter(|s| !s.is_empty())
                        .map(str::to_ascii_lowercase),
                );
            }
        } else {
            if !tag::valid(&key, 3) {
                return invalid("Unicode locale attribute", input, 0);
            }
            if op == ADD {
                parts.insert(0, key);
            } else if let Some(index) = parts
                .iter()
                .take_while(|s| s.len() != 2)
                .position(|s| s == &key)
            {
                parts.remove(index);
            }
        }
        if parts.is_empty() {
            self.extensions.remove(&b'u');
        } else {
            self.extensions.insert(b'u', tag::unicode_extension(&parts));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn snapshot(builder: &Builder) -> Locale {
        tag::finish(builder.base.clone(), builder.extensions.clone()).normalized(false)
    }

    #[test]
    fn private_variants_belong_only_to_the_snapshot() {
        let mut b = Builder::default();
        b.change(TAG, 0, &units("en-US-POSIX-x-raw-lvariant-WIN"), None)
            .unwrap();
        let first = snapshot(&b);
        b.change(CLEAR_EXTENSIONS, 0, &[], None).unwrap();
        assert_eq!(first.variant, units("POSIX_WIN"));
        assert_eq!(first.extensions.as_deref(), Some("x-raw"));
        assert_eq!(snapshot(&b).variant, units("POSIX"));
        assert_eq!(snapshot(&b).extensions, None);
    }

    #[test]
    fn malformed_updates_keep_prior_extensions_and_base() {
        let mut b = Builder::default();
        b.change(TAG, 0, &units("fr-CA-u-ca-gregory"), None)
            .unwrap();
        let before = snapshot(&b);
        assert_eq!(
            b.change(KEYWORD, 0, &units("ca"), Some(&units("abc-de")))
                .unwrap_err()
                .0,
            4
        );
        assert_eq!(b.change(TAG, 0, &units("en-US-x"), None).unwrap_err().0, 6);
        assert_eq!(
            b.change(VARIANT, 0, &units("POSIX-aa"), None)
                .unwrap_err()
                .0,
            6
        );
        assert!(snapshot(&b) == before);
    }
}

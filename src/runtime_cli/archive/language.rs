use crate::runtime_cli::archive::object::PayloadAllocator;

mod distribution;
mod fdlibm;
mod native_library;

use std::{collections::BTreeSet, sync::LazyLock};

use javawc::{
    java::{
        identifier::{character_property, identifier_flags},
        source_version::NameQuery,
    },
    wasm::archive_runtime::{self as abi, Import, math::Unary},
};
use regex::Regex;
use wasmtime::{ArrayRef, ArrayRefPre, Caller, EqRef, Linker, Result, Rooted, StructRef, Val};

use super::{
    Runtime,
    http::{char_array, units},
};

pub(super) const PLATFORM_LINE_SEPARATOR: &str = if cfg!(windows) { "\r\n" } else { "\n" };

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    use crate::runtime_cli::heap;

    native_library::link(linker, runtime)?;
    linker.func_wrap(abi::MODULE, Import::AvailableProcessors.name(), || {
        std::thread::available_parallelism()
            .map_or(1, |count| count.get().min(i32::MAX as usize) as i32)
    })?;
    linker.func_wrap(
        abi::MODULE,
        Import::HeapTotalMemory.name(),
        |caller: Caller<'_, T>| heap::capacity(caller),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HeapFreeMemory.name(),
        |caller: Caller<'_, T>| heap::free_memory(caller),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::HeapMaxMemory.name(),
        |caller: Caller<'_, T>| heap::max_memory(caller),
    )?;
    linker.func_wrap(abi::MODULE, Import::MathSin.name(), f64::sin)?;
    linker.func_wrap(abi::MODULE, Import::MathCos.name(), f64::cos)?;
    linker.func_wrap(abi::MODULE, Import::MathAtan2.name(), f64::atan2)?;
    linker.func_wrap(abi::MODULE, Import::MathHypot.name(), f64::hypot)?;
    linker.func_wrap(
        abi::MODULE,
        Import::MathUnary.name(),
        |value: f64, index: i32| {
            let operation = Unary::from_index(index)
                .ok_or_else(|| wasmtime::Error::msg("invalid floating-point operation"))?;
            Ok(match operation {
                Unary::Acos => value.acos(),
                Unary::Asin => value.asin(),
                Unary::Atan => value.atan(),
                Unary::Tan => value.tan(),
                Unary::Cosh => value.cosh(),
                Unary::Sinh => value.sinh(),
                Unary::Tanh => value.tanh(),
                Unary::Exp => value.exp(),
                Unary::Expm1 => value.exp_m1(),
                Unary::Log => value.ln(),
                Unary::Log10 => value.log10(),
                Unary::Log1p => value.ln_1p(),
                Unary::Cbrt => value.cbrt(),
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::MathPow.name(),
        |base: f64, exponent: f64| {
            if (base.abs() == 1.0 && exponent.is_infinite())
                || (base.is_nan() && exponent != 0.0)
                || exponent.is_nan()
            {
                f64::NAN
            } else {
                base.powf(exponent)
            }
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::MathFmaDouble.name(), f64::mul_add)?;
    linker.func_wrap(abi::MODULE, Import::MathFmaFloat.name(), f32::mul_add)?;
    linker.func_wrap(
        abi::MODULE,
        Import::RandomInitialSeed.name(),
        move |mut caller: Caller<'_, T>, clock: i64| -> Result<i64> {
            let setting = runtime(caller.data_mut())
                .properties
                .get("java.util.secureRandomSeed");
            initial_seed(
                setting.map(String::as_str),
                clock,
                openssl::rand::rand_bytes,
            )
        },
    )?;
    linker.func_wrap(abi::MODULE, Import::RandomGrid.name(), distribution::grid)?;
    linker.func_wrap(abi::MODULE, Import::RandomSample.name(), distribution::step)?;
    linker.func_wrap(
        abi::MODULE,
        Import::RandomGaussianScale.name(),
        |radius: f64| (-2.0 * fdlibm::log(radius) / radius).sqrt(),
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::FloatRemainder.name(),
        |left: f32, right: f32| left % right,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::DoubleRemainder.name(),
        |left: f64, right: f64| left % right,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::AccessFlagQuery.name(),
        javawc::java::access_flags::Query::run,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::IdentifierFlags.name(),
        identifier_flags,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CharacterProperty.name(),
        character_property,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SourceNameCheck.name(),
        |mut caller: Caller<'_, T>,
         text: Rooted<ArrayRef>,
         runtime: i32,
         language: i32,
         query: i32| {
            let query = NameQuery::from_id(query)
                .ok_or_else(|| wasmtime::Error::msg("invalid Java source name query"))?;
            let units = units(&mut caller, &text)?;
            Ok(query.check(&units, runtime, language).map_or(-1, i32::from))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemProperty.name(),
        move |mut caller: Caller<'_, T>, key: Rooted<ArrayRef>, release: i32| {
            let name = units(&mut caller, &key)?;
            let value = property(runtime(caller.data_mut()), &name, release);
            value
                .map(|value| char_array(&mut caller, &key, value))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemLineSeparator.name(),
        move |mut caller: Caller<'_, T>, template: Rooted<ArrayRef>| {
            let value = runtime(caller.data_mut())
                .line_separator()
                .encode_utf16()
                .collect::<Vec<_>>();
            char_array(&mut caller, &template, value)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SetSystemProperty.name(),
        move |mut caller: Caller<'_, T>,
              key: Rooted<ArrayRef>,
              value: Option<Rooted<ArrayRef>>,
              release: i32| {
            let name = units(&mut caller, &key)?;
            let replacement = value.map(|value| units(&mut caller, &value)).transpose()?;
            let runtime = runtime(caller.data_mut());
            let previous = property(runtime, &name, release);
            replace_property(runtime, name, replacement, release);
            previous
                .map(|value| char_array(&mut caller, &key, value))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemPropertiesMap.name(),
        move |mut caller: Caller<'_, T>, operation: i32, replacement: Option<Rooted<EqRef>>| {
            use abi::system_properties as op;

            let installed = runtime(caller.data_mut()).system_properties.clone();
            if operation == op::CURRENT || operation == op::INSTALL && installed.is_some() {
                return Ok(installed.map(|map| map.to_rooted(&mut caller)));
            }
            if !matches!(operation, op::INSTALL | op::REPLACE) {
                return Err(wasmtime::format_err!("invalid system properties operation"));
            }
            let owned = replacement
                .map(|map| map.to_owned_rooted(&mut caller))
                .transpose()?;
            let canonical = runtime(caller.data_mut());
            canonical.system_properties = owned;
            if operation == op::REPLACE && replacement.is_none() {
                canonical.properties = canonical
                    .environment
                    .iter()
                    .filter_map(|(name, value)| {
                        name.strip_prefix(javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX)
                            .map(|key| (key.to_owned(), value.clone()))
                    })
                    .collect();
                canonical.property_overrides.clear();
                canonical.refresh_post_redirect();
            }
            Ok(replacement)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemPropertiesSnapshot.name(),
        move |mut caller: Caller<'_, T>,
              result: Rooted<ArrayRef>,
              chars: Rooted<ArrayRef>,
              string: Rooted<StructRef>,
              release: i32| {
            let state = runtime(caller.data_mut());
            let keys = STANDARD_PROPERTIES
                .iter()
                .copied()
                .chain(state.properties.keys().map(String::as_str))
                .map(|name| name.encode_utf16().collect::<Vec<_>>())
                .chain(state.property_overrides.keys().cloned())
                .collect::<BTreeSet<_>>();
            let entries = keys
                .into_iter()
                .filter_map(|key| property(state, &key, release).map(|value| (key, value)))
                .collect();
            super::properties::as_guest(&mut caller, &chars, &string, result, entries)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemEnvironment.name(),
        move |mut caller: Caller<'_, T>, key: Rooted<ArrayRef>| {
            let text = units(&mut caller, &key)?;
            let Ok(name) = String::from_utf16(&text) else {
                return Ok(None);
            };
            if !guest_environment_name(&name) {
                return Ok(None);
            }
            let Some(value) = runtime(caller.data_mut()).environment.get(&name).cloned() else {
                return Ok(None);
            };
            char_array(&mut caller, &key, value.encode_utf16()).map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemEnvironmentPresent.name(),
        move |mut caller: Caller<'_, T>, key: Rooted<ArrayRef>| {
            let text = units(&mut caller, &key)?;
            let Ok(name) = String::from_utf16(&text) else {
                return Ok(None);
            };
            // Only nullness is observed. Reuse the key as a non-null token
            // without copying the value into the guest, even for empty values.
            let present = guest_environment_name(&name)
                && runtime(caller.data_mut()).environment.contains_key(&name);
            Ok(present.then_some(key))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemEnvironmentSnapshot.name(),
        move |mut caller: Caller<'_, T>,
              result: Rooted<ArrayRef>,
              chars: Rooted<ArrayRef>,
              string: Rooted<StructRef>| {
            let mut entries: Vec<_> = runtime(caller.data_mut())
                .environment
                .iter()
                .filter(|(name, _)| guest_environment_name(name))
                .map(|(name, value)| {
                    (
                        name.encode_utf16().collect(),
                        value.encode_utf16().collect(),
                    )
                })
                .collect();
            entries.sort_unstable();
            super::properties::as_guest(&mut caller, &chars, &string, result, entries)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ParseRuntimeVersion.name(),
        |mut caller: Caller<'_, T>, text: Rooted<ArrayRef>, template: Rooted<ArrayRef>| {
            let text = units(&mut caller, &text)?;
            let Ok(text) = String::from_utf16(&text) else {
                return Ok(None);
            };
            let Some(parts) = version_numbers(&text) else {
                return Ok(None);
            };
            let ty = template.ty(&caller)?;
            let allocator = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &allocator, &parts.map(Val::I32)).map(Some)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SplitString.name(),
        |mut caller: Caller<'_, T>,
         input: Rooted<ArrayRef>,
         pattern: Rooted<ArrayRef>,
         limit: i32,
         result: Rooted<ArrayRef>,
         string: Rooted<StructRef>| {
            let text = units(&mut caller, &input)?;
            let pattern = units(&mut caller, &pattern)?;
            let Some(pieces) = split(&text, &pattern, limit) else {
                return Ok(None);
            };
            let ty = string.ty(&caller)?;
            let constructor = PayloadAllocator::new(&mut caller, ty);
            let mut strings = Vec::with_capacity(pieces.len());
            for piece in pieces {
                let chars = char_array(&mut caller, &input, piece.iter().copied())?;
                let value = Val::AnyRef(Some(chars.to_anyref()));
                let string = PayloadAllocator::allocate(&mut caller, &constructor, &[value])?;
                strings.push(Val::AnyRef(Some(string.to_anyref())));
            }
            let ty = result.ty(&caller)?;
            let allocator = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &allocator, &strings).map(Some)
        },
    )?;
    Ok(())
}

const STANDARD_PROPERTIES: &[&str] = &[
    "java.specification.version",
    "java.vm.specification.version",
    "java.vm.specification.name",
    "java.vm.specification.vendor",
    "java.class.version",
    "java.vm.name",
    "java.vm.vendor",
    "java.vm.version",
    "java.class.path",
    "java.library.path",
    "os.name",
    "os.arch",
    "os.version",
    "file.separator",
    "path.separator",
    "user.dir",
    abi::filesystem::temporary::PROPERTY,
    "line.separator",
];

fn guest_environment_name(name: &str) -> bool {
    use javawc::wasm::{LAUNCH_COMMAND_ENV, LAUNCH_VM_ARGUMENTS_ENV, SYSTEM_PROPERTY_ENV_PREFIX};

    !name.starts_with(SYSTEM_PROPERTY_ENV_PREFIX)
        && !matches!(
            name,
            abi::ASSERTION_OPTIONS_ENV
                | abi::management::RUNTIME_ARGUMENTS_ENV
                | LAUNCH_COMMAND_ENV
                | LAUNCH_VM_ARGUMENTS_ENV
        )
}

fn property(runtime: &Runtime, key: &[u16], release: i32) -> Option<Vec<u16>> {
    if let Some(value) = runtime.property_overrides.get(key) {
        return value.clone();
    }
    let key = String::from_utf16(key).ok()?;
    if let Some(value) = runtime.properties.get(&key) {
        return Some(value.encode_utf16().collect());
    }
    system_property(&key, release).map(|value| value.encode_utf16().collect())
}

const STRICT_POST_REDIRECT: &str = "http.strictPostRedirect";

impl Runtime {
    // A CookieHandler may change the property while the transport is waiting
    // for a response callback. Publish it independently of the Wasm store.
    pub(super) fn refresh_post_redirect(&self) {
        let enabled = self
            .properties
            .get(STRICT_POST_REDIRECT)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        self.strict_post_redirect
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }
}

fn replace_property(runtime: &mut Runtime, key: Vec<u16>, value: Option<Vec<u16>>, release: i32) {
    runtime.property_overrides.remove(&key);
    let Ok(name) = String::from_utf16(&key) else {
        if value.is_some() {
            runtime.property_overrides.insert(key, value);
        }
        return;
    };
    if let Some(text) = value
        .as_deref()
        .and_then(|value| String::from_utf16(value).ok())
    {
        let refresh = name == STRICT_POST_REDIRECT;
        runtime.properties.insert(name, text);
        if refresh {
            runtime.refresh_post_redirect();
        }
        return;
    }
    runtime.properties.remove(&name);
    if name == STRICT_POST_REDIRECT {
        runtime.refresh_post_redirect();
    }
    // Keep the original UTF-16 when it cannot be represented by a Rust string,
    // and remember when a property supplied by the runtime was removed.
    if value.is_some() || system_property(&name, release).is_some() {
        runtime.property_overrides.insert(key, value);
    }
}

fn system_property(name: &str, release: i32) -> Option<String> {
    Some(match name {
        "java.specification.version" | "java.vm.specification.version" if release == 8 => {
            "1.8".into()
        }
        "java.specification.version" | "java.vm.specification.version" => release.to_string(),
        "java.class.version" => format!("{}.0", release + 44),
        "java.vm.name" => "JavaWC".into(),
        "java.vm.vendor" => "JavaWC".into(),
        "java.vm.version" => env!("CARGO_PKG_VERSION").into(),
        "java.vm.specification.name" => "Java Virtual Machine Specification".into(),
        "java.vm.specification.vendor" => "Oracle Corporation".into(),
        "java.class.path" | "java.library.path" => String::new(),
        "os.name" => super::management::system_name(),
        "os.arch" => super::management::architecture().into(),
        "os.version" => super::management::system_version(),
        "file.separator" => "/".into(),
        "path.separator" => ":".into(),
        "user.dir" => abi::filesystem::ROOT.into(),
        abi::filesystem::temporary::PROPERTY => abi::filesystem::temporary::DEFAULT.into(),
        "line.separator" => PLATFORM_LINE_SEPARATOR.into(),
        _ => return None,
    })
}

fn version_numbers(text: &str) -> Option<[i32; 4]> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\A(?P<numbers>[1-9][0-9]*(?:(?:\.0)*\.[1-9][0-9]*)*)",
            r"(?:(?:-[a-zA-Z0-9]+)?\+(?P<build>0|[1-9][0-9]*)(?:-[-a-zA-Z0-9.]+)?",
            r"|-[a-zA-Z0-9]+(?:-[-a-zA-Z0-9.]+)?|\+-[-a-zA-Z0-9.]+)?\z",
        ))
        .expect("Java runtime version grammar")
    });
    let matched = VERSION.captures(text)?;
    let mut version = [0; 4];
    for (index, value) in matched.name("numbers")?.as_str().split('.').enumerate() {
        let Ok(number) = value.parse() else {
            return Some([0; 4]);
        };
        if let Some(component) = version.get_mut(index) {
            *component = number;
        }
    }
    if let Some(build) = matched.name("build")
        && build.as_str().parse::<i32>().is_err()
    {
        return Some([0; 4]);
    }
    Some(version)
}

fn split<'a>(input: &'a [u16], pattern: &[u16], limit: i32) -> Option<Vec<&'a [u16]>> {
    let literal = match pattern {
        &[unit]
            if !b".$|()[{^?*+\\"
                .iter()
                .any(|&special| unit == u16::from(special))
                && !(0xd800..=0xdfff).contains(&unit) =>
        {
            Some(unit)
        }
        &[92, unit] if matches!(u8::try_from(unit), Ok(ch) if ch.is_ascii_punctuation()) => {
            Some(unit)
        }
        _ => None,
    };
    if let Some(literal) = literal {
        let matches = input
            .iter()
            .enumerate()
            .filter_map(|(index, &unit)| (unit == literal).then_some((index, index + 1)));
        return Some(split_at(input, matches, limit));
    }
    let pattern = String::from_utf16(pattern).ok()?;
    let regex = Regex::new(&pattern).ok()?;
    let decoded = String::from_utf16_lossy(input);
    let mut utf16 = 0;
    let mut offsets = vec![0; decoded.len() + 1];
    for (utf8, ch) in decoded.char_indices() {
        offsets[utf8] = utf16;
        utf16 += ch.len_utf16();
    }
    offsets[decoded.len()] = utf16;
    let matches = regex
        .find_iter(&decoded)
        .map(|found| (offsets[found.start()], offsets[found.end()]));
    Some(split_at(input, matches, limit))
}

fn split_at(
    input: &[u16],
    matches: impl Iterator<Item = (usize, usize)>,
    limit: i32,
) -> Vec<&[u16]> {
    let mut pieces = Vec::new();
    let mut start = 0;
    for (left, right) in matches {
        if right == 0 {
            continue;
        }
        if limit > 0 && pieces.len() == limit as usize - 1 {
            break;
        }
        pieces.push(&input[start..left]);
        start = right;
    }
    if pieces.is_empty() {
        return vec![input];
    }
    pieces.push(&input[start..]);
    if limit == 0 {
        pieces.truncate(
            pieces
                .iter()
                .rposition(|part| !part.is_empty())
                .map_or(0, |index| index + 1),
        );
    }
    pieces
}

fn initial_seed(
    setting: Option<&str>,
    clock: i64,
    entropy: impl FnOnce(&mut [u8]) -> std::result::Result<(), openssl::error::ErrorStack>,
) -> Result<i64> {
    if !setting.is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        return Ok(clock);
    }
    let mut bytes = [0; 8];
    entropy(&mut bytes)?;
    Ok(i64::from_be_bytes(bytes))
}

#[test]
fn splittable_random_seed_setting() {
    for setting in [None, Some("false"), Some(" true"), Some("1")] {
        assert_eq!(
            initial_seed(setting, 42, |_| panic!("unexpected entropy request")).unwrap(),
            42
        );
    }
    let seed = initial_seed(Some("TrUe"), 42, |out| {
        out.copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        Ok(())
    })
    .unwrap();
    assert_eq!(seed, 0x0102030405060708);
    assert!(initial_seed(Some("true"), 42, |_| Err(openssl::error::ErrorStack::get())).is_err());
}

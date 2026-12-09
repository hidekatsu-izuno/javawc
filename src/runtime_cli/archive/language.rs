use crate::runtime_cli::archive::object::PayloadAllocator;

use std::sync::LazyLock;

use javawc::{
    java::{
        identifier::{character_property, identifier_flags},
        source_version::NameQuery,
    },
    wasm::archive_runtime::{self as abi, Import},
};
use regex::Regex;
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val};

use super::{
    Runtime,
    http::{char_array, units},
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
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
            let text = units(&mut caller, &key)?;
            let Ok(name) = String::from_utf16(&text) else {
                return Ok(None);
            };
            let Some(value) = runtime(caller.data_mut())
                .properties
                .get(&name)
                .cloned()
                .or_else(|| system_property(&name, release))
            else {
                return Ok(None);
            };
            char_array(&mut caller, &key, value.encode_utf16()).map(Some)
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
            let Some(value) = runtime(caller.data_mut()).environment.get(&name).cloned() else {
                return Ok(None);
            };
            char_array(&mut caller, &key, value.encode_utf16()).map(Some)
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

fn system_property(name: &str, release: i32) -> Option<String> {
    Some(match name {
        "java.specification.version" | "java.vm.specification.version" if release == 8 => {
            "1.8".into()
        }
        "java.specification.version" | "java.vm.specification.version" => release.to_string(),
        "java.class.version" => format!("{}.0", release + 44),
        "java.awt.headless" => "true".into(),
        "java.vm.name" => "JavaWC".into(),
        "file.separator" => "/".into(),
        "path.separator" => ":".into(),
        "user.dir" => abi::filesystem::ROOT.into(),
        "line.separator" => if cfg!(windows) { "\r\n" } else { "\n" }.into(),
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

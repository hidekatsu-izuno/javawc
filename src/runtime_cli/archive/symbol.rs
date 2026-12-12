//! Java nominal descriptors. No class loader or runtime mirrors are involved.
use super::http::{GuestArray, char_array, units};
use javawc::wasm::archive_runtime::{Import, MODULE, symbol::*};
use wasmtime::{Caller, Linker, Result};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::SymbolicDescriptor.name(),
        |mut caller: Caller<'_, T>,
         chars: GuestArray,
         operation: i32,
         arg: i32,
         release: i32|
         -> Result<(i32, Option<GuestArray>)> {
            let Ok(text) = String::from_utf16(&units(&mut caller, &chars)?) else {
                return Ok((INVALID, None));
            };
            let Some((number, result)) = evaluate(&text, operation, arg, release) else {
                return Ok((INVALID, None));
            };
            let value = result
                .map(|s| char_array(&mut caller, &chars, s.encode_utf16()))
                .transpose()?;
            Ok((number, value))
        },
    )?;
    Ok(())
}

fn primitive(name: &str) -> Option<&'static str> {
    Some(match name {
        "B" => "byte",
        "C" => "char",
        "D" => "double",
        "F" => "float",
        "I" => "int",
        "J" => "long",
        "S" => "short",
        "Z" => "boolean",
        "V" => "void",
        _ => return None,
    })
}

fn valid_name(name: &str) -> bool {
    !name.contains(['.', ';', '[']) && name.split('/').all(|s| !s.is_empty())
}

fn take_type<'a>(text: &mut &'a str, allow_void: bool) -> Option<&'a str> {
    let start = *text;
    let base = start.trim_start_matches('[');
    let rank = start.len() - base.len();
    if rank > 255 {
        return None;
    }
    let n = if let Some(rest) = base.strip_prefix('L') {
        let (name, _) = rest.split_once(';')?;
        if !valid_name(name) {
            return None;
        }
        name.len() + 2
    } else {
        let tag = base.get(..1)?;
        primitive(tag)?;
        if tag == "V" && (!allow_void || rank != 0) {
            return None;
        }
        1
    };
    let (ty, rest) = start.split_at(rank + n);
    *text = rest;
    Some(ty)
}

fn display(ty: &str) -> String {
    let base = ty.trim_start_matches('[');
    let name =
        primitive(base).unwrap_or_else(|| base[1..base.len() - 1].rsplit('/').next().unwrap());
    format!("{name}{}", "[]".repeat(ty.len() - base.len()))
}

fn evaluate(text: &str, operation: i32, arg: i32, release: i32) -> Option<(i32, Option<String>)> {
    let string = |s: String| Some((0, Some(s)));
    let number = |n| Some((n, None));
    if operation == ENTRY && text.starts_with('[') {
        evaluate(text, CLASS, 0, release)?;
        return string(text.to_owned());
    }
    if matches!(operation, BINARY | INTERNAL | ENTRY) {
        if operation == BINARY && text.contains('/') {
            return None;
        }
        let name = if operation == BINARY {
            text.replace('.', "/")
        } else {
            text.to_owned()
        };
        return valid_name(&name).then(|| (0, Some(format!("L{name};"))));
    }
    if matches!(
        operation,
        METHOD | COUNT | PARAMETER | RETURN | METHOD_DISPLAY | METHOD_STRING
    ) {
        let mut rest = text.strip_prefix('(')?;
        let mut parameters = Vec::new();
        while !rest.starts_with(')') {
            parameters.push(take_type(&mut rest, false)?);
        }
        rest = &rest[1..];
        let result = take_type(&mut rest, true)?;
        if !rest.is_empty() {
            return None;
        }
        return match operation {
            METHOD => number(0),
            COUNT => number(parameters.len() as i32),
            PARAMETER => match parameters.get(arg as usize) {
                Some(ty) => string(ty.to_string()),
                None => number(BOUNDS),
            },
            RETURN => string(result.to_owned()),
            _ => {
                let args = parameters
                    .iter()
                    .map(|s| display(s))
                    .collect::<Vec<_>>()
                    .join(",");
                let desc = format!("({args}){}", display(result));
                string(if operation == METHOD_STRING {
                    format!("MethodTypeDesc[{desc}]")
                } else {
                    desc
                })
            }
        };
    }
    let mut rest = text;
    let ty = take_type(&mut rest, true)?;
    if !rest.is_empty() {
        return None;
    }
    let base = ty.trim_start_matches('[');
    let rank = ty.len() - base.len();
    match operation {
        CLASS => number(0),
        PRIMITIVE => number(i32::from(ty.len() == 1)),
        IS_ARRAY => number(i32::from(rank > 0)),
        REFERENCE => number(i32::from(ty.starts_with('L'))),
        COMPONENT => Some((0, ty.strip_prefix('[').map(str::to_owned))),
        ARRAY if ty != "V" && arg > 0 && arg as usize + rank <= 255 => {
            string(format!("{}{ty}", "[".repeat(arg as usize)))
        }
        PACKAGE => string(
            ty.strip_prefix('L')
                .and_then(|s| s.rsplit_once('/'))
                .map_or_else(String::new, |(package, _)| package.replace('/', ".")),
        ),
        DISPLAY => string(display(ty)),
        CLASS_STRING => string(if ty.len() == 1 {
            format!("PrimitiveClassDesc[{}]", display(ty))
        } else if release < 25 {
            format!("ClassDesc[{}]", display(ty))
        } else if rank > 0 {
            format!("ArrayClassDesc[{}, {rank}]", display(base))
        } else {
            format!("ClassOrInterfaceDesc[{}]", display(ty))
        }),
        _ => None,
    }
}

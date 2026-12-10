//! Host-side parsing and formatting for Java MessageFormat.

mod decimal_symbols;
mod decimal_format;
mod number;
mod pattern;

use javawc::wasm::archive_runtime::{Import, MODULE, message_format as abi};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, Val,
    error::Context,
};

use super::{
    http::{GuestArray, char_array, units},
    locale,
    object::PayloadAllocator,
};
use number::{Number, Style, Symbols};
use pattern::{Format, Part, Program};

type Handle = Rooted<ExternRef>;
type Object = Rooted<StructRef>;

pub(super) fn formatter_symbols(release: i32, locale: &[String; 4]) -> (char, char, char, usize) {
    number::symbols(release, locale).formatter()
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    decimal_symbols::link(linker)?;
    decimal_format::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::MessageCompile.name(),
        |mut caller: Caller<'_, T>,
         chars: GuestArray,
         release: i32,
         has_locale: i32|
         -> Result<(Option<Handle>, Option<GuestArray>, i32)> {
            let input = units(&mut caller, &chars)?;
            match Program::compile(&input, release) {
                Ok(program) => {
                    if has_locale == 0
                        && program.parts.iter().any(|part| {
                            matches!(
                                part,
                                Part::Argument {
                                    format: Format::Number(_),
                                    ..
                                }
                            )
                        })
                    {
                        return Ok((None, None, abi::NULL_LOCALE));
                    }
                    Ok((Some(ExternRef::new(&mut caller, program)?), None, 0))
                }
                Err(error) => Ok((
                    None,
                    Some(char_array(&mut caller, &chars, error.message)?),
                    if error.unsupported {
                        abi::UNSUPPORTED
                    } else {
                        0
                    },
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::MessageStep.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         template: GuestArray,
         index: i32|
         -> Result<(i32, i32, Option<GuestArray>)> {
            let program = program(&caller, &handle)?;
            match program.parts.get(index as usize) {
                Some(Part::Argument { index, format }) => Ok((*index as i32, format.tag(), None)),
                Some(Part::Literal(text)) => {
                    let text = text.clone();
                    Ok((
                        abi::LITERAL,
                        0,
                        Some(char_array(&mut caller, &template, text)?),
                    ))
                }
                None => Ok((abi::END, 0, None)),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::MessagePattern.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let text = program(&caller, &handle)?.pattern();
            char_array(&mut caller, &template, text)
        },
    )?;
    linker.func_wrap(MODULE, Import::MessageRender.name(), render::<T>)?;
    linker.func_wrap(MODULE, Import::MessageParse.name(), parse::<T>)?;
    Ok(())
}

fn program<'a, T>(caller: &'a Caller<'_, T>, handle: &'a Handle) -> Result<&'a Program> {
    handle
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid message format program")
}

fn render<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    template: GuestArray,
    index: i32,
    integral: i32,
    bits: i64,
    locale: Option<Object>,
    release: i32,
) -> Result<Option<GuestArray>> {
    let location = locale
        .as_ref()
        .map(|locale| locale::decimal_locale(&mut caller, locale))
        .transpose()?;
    let part = program(&caller, &handle)?
        .parts
        .get(index as usize)
        .context("invalid message format position")?;
    let number = if integral != 0 {
        Number::Int(bits)
    } else {
        Number::Float(f64::from_bits(bits as u64))
    };
    let text = match part {
        Part::Argument {
            format: Format::Choice(choice),
            ..
        } => {
            let Some(choice) = choice.select(number.as_float()) else {
                return Ok(None);
            };
            choice.to_vec()
        }
        Part::Argument { format, .. } => {
            let Some(location) = location else {
                return Ok(None);
            };
            let style = match format {
                Format::Number(style) => style,
                _ => &Style::Number,
            };
            let text = number::symbols(release, &location).format(style, number);
            text.encode_utf16().collect()
        }
        Part::Literal(_) => unreachable!("literal message format position"),
    };
    char_array(&mut caller, &template, text).map(Some)
}

enum Parsed {
    Text(Vec<u16>),
    Number(Number),
}

fn parse<T>(
    mut caller: Caller<'_, T>,
    handle: Handle,
    source: Option<GuestArray>,
    start: i32,
    string_template: Object,
    chars_template: GuestArray,
    long_template: Object,
    double_template: Object,
    array_template: GuestArray,
    locale: Option<Object>,
    release: i32,
) -> Result<(Option<GuestArray>, i32, i32)> {
    let location = locale
        .as_ref()
        .map(|locale| locale::decimal_locale(&mut caller, locale))
        .transpose()?;
    let symbols = location
        .as_ref()
        .map(|location| number::symbols(release, location));
    let (results, end) = if let Some(source) = source {
        let source = units(&mut caller, &source)?;
        let program = program(&caller, &handle)?;
        match parse_parts(program, &source, start, symbols) {
            Ok(output) => output,
            Err(offset) => return Ok((None, start, offset)),
        }
    } else {
        (Vec::new(), start)
    };
    let string = allocator(&mut caller, &string_template)?;
    let long = allocator(&mut caller, &long_template)?;
    let double = allocator(&mut caller, &double_template)?;
    let mut values = Vec::with_capacity(results.len());
    for parsed in results {
        let value = match parsed {
            Some(Parsed::Text(text)) => {
                locale::java_string(&mut caller, &string, &chars_template, text)?
            }
            Some(Parsed::Number(number)) => {
                let (allocator, value) = match number {
                    Number::Int(value) => (&long, Val::I64(value)),
                    Number::Float(value) => (&double, Val::F64(value.to_bits())),
                };
                let object = PayloadAllocator::allocate(&mut caller, allocator, &[value])?;
                Val::AnyRef(Some(object.to_anyref()))
            }
            None => Val::AnyRef(None),
        };
        values.push(value);
    }
    let ty = array_template.ty(&caller)?;
    let allocator = ArrayRefPre::new(&mut caller, ty);
    let array = ArrayRef::new_fixed(&mut caller, &allocator, &values)?;
    Ok((Some(array), end, -1))
}

fn allocator<T>(caller: &mut Caller<'_, T>, object: &Object) -> Result<PayloadAllocator> {
    let ty = object.ty(&*caller)?;
    Ok(PayloadAllocator::new(caller, ty))
}

fn parse_parts(
    program: &Program,
    source: &[u16],
    start: i32,
    symbols: Option<&Symbols>,
) -> std::result::Result<(Vec<Option<Parsed>>, i32), i32> {
    let mut cursor = usize::try_from(start).map_err(|_| start)?;
    let mut results = std::iter::repeat_with(|| None)
        .take(program.argument_count)
        .collect::<Vec<_>>();
    for (position, part) in program.parts.iter().enumerate() {
        let tail = source.get(cursor..).ok_or(cursor as i32)?;
        match part {
            Part::Literal(text) if tail.starts_with(text) => cursor += text.len(),
            Part::Literal(_) => return Err(cursor as i32),
            Part::Argument {
                index,
                format: Format::Plain,
            } => {
                let length = if let Some(Part::Literal(separator)) = program.parts.get(position + 1)
                {
                    tail.windows(separator.len())
                        .position(|candidate| candidate == separator)
                        .ok_or(cursor as i32)?
                } else {
                    tail.len()
                };
                let text = &tail[..length];
                if text
                    .iter()
                    .copied()
                    .ne(format!("{{{index}}}").encode_utf16())
                {
                    results[*index] = Some(Parsed::Text(text.to_vec()));
                }
                cursor += length;
            }
            Part::Argument { index, format } => {
                let parsed = match format {
                    Format::Number(style) => symbols.and_then(|symbols| symbols.parse(style, tail)),
                    Format::Choice(choice) => choice
                        .parse(tail)
                        .map(|(value, length)| (Number::Float(value), length)),
                    Format::Plain => unreachable!(),
                };
                let (number, length) = parsed.ok_or(cursor as i32)?;
                results[*index] = Some(Parsed::Number(number));
                cursor += length;
            }
        }
    }
    Ok((results, cursor as i32))
}

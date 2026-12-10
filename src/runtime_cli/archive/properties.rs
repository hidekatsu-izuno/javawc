use std::sync::Mutex;

use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, ensure,
    error::Context,
};

use super::{
    Runtime,
    http::{char_array, units},
    locale::java_string,
    object::{Payload, PayloadAllocator},
    structured,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::PropertyBundleEntries.name(),
        move |mut caller: Caller<'_, T>,
              input: Rooted<ExternRef>,
              chars: Rooted<ArrayRef>,
              string: Rooted<StructRef>,
              result: Rooted<ArrayRef>,
              characters: i32,
              release: i32| {
            let text = if characters != 0 {
                structured::take_chars(&caller, &input)?
            } else {
                let bytes = structured::take_bytes(&caller, &input)?;
                let encoding = runtime(caller.data_mut())
                    .properties
                    .get("java.util.PropertyResourceBundle.encoding");
                match decode(&bytes, release, encoding.map(String::as_str)) {
                    Ok(text) => text,
                    Err(length) => return Ok((length, None)),
                }
            };
            let (entries, malformed) = Lines::new(release >= 11).feed(&text, true);
            if malformed {
                return Ok((-1, None));
            }
            as_guest(&mut caller, &chars, &string, result, entries).map(|array| (0, Some(array)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PropertyLoadChunk.name(),
        |mut caller: Caller<'_, T>,
         state: Option<Rooted<ExternRef>>,
         buffer: Rooted<ArrayRef>,
         count: i32,
         chars: Rooted<ArrayRef>,
         string: Rooted<StructRef>,
         result: Rooted<ArrayRef>,
         characters: i32,
         release: i32| {
            let state = match state {
                Some(state) => state,
                None => ExternRef::new(&mut caller, Mutex::new(Lines::new(release >= 11)))?,
            };
            let count = count.max(0) as u32;
            ensure!(
                count <= buffer.len(&caller)?,
                "invalid properties input range"
            );
            let text = buffer
                .elems(&mut caller)?
                .take(count as usize)
                .map(|value| {
                    let unit = value.unwrap_i32();
                    if characters != 0 {
                        unit as u16
                    } else {
                        u16::from(unit as u8)
                    }
                })
                .collect::<Vec<_>>();
            let (entries, malformed) = state
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Mutex<Lines>>())
                .context("invalid properties loading state")?
                .lock()
                .expect("properties tokenizer")
                .feed(&text, count == 0);
            let array = as_guest(&mut caller, &chars, &string, result, entries)?;
            Ok((state, array, i32::from(malformed)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PropertyStoreText.name(),
        |mut caller: Caller<'_, T>,
         pairs: Rooted<ArrayRef>,
         chars: Rooted<ArrayRef>,
         sorted: i32,
         unicode: i32| {
            let entries = pairs.elems(&mut caller)?.collect::<Vec<_>>();
            let mut decoded = Vec::with_capacity(entries.len() / 2);
            for pair in entries.chunks_exact(2) {
                let key = string_units(&mut caller, &pair[0])?;
                let value = string_units(&mut caller, &pair[1])?;
                decoded.push((key, value));
            }
            if sorted != 0 {
                decoded.sort_by(|(key, _), (other, _)| key.cmp(other));
            }
            let mut output = Vec::new();
            for (key, value) in decoded {
                escape(&mut output, &key, true, unicode != 0);
                output.push(u16::from(b'='));
                escape(&mut output, &value, false, unicode != 0);
                output.push(10);
            }
            char_array(&mut caller, &chars, output)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PropertyStoreComment.name(),
        |mut caller: Caller<'_, T>, chars: Rooted<ArrayRef>| {
            let comment = units(&mut caller, &chars)?;
            let mut input = comment.into_iter().peekable();
            let mut output = vec![u16::from(b'#')];
            while let Some(unit) = input.next() {
                match unit {
                    10 | 13 => {
                        if unit == 13 && input.peek() == Some(&10) {
                            input.next();
                        }
                        output.push(10);
                        if !matches!(input.peek(), Some(33 | 35)) {
                            output.push(u16::from(b'#'));
                        }
                    }
                    256.. => unicode_escape(&mut output, unit),
                    _ => output.push(unit),
                }
            }
            output.push(10);
            char_array(&mut caller, &chars, output)
        },
    )?;
    Ok(())
}

type Entry = (Vec<u16>, Vec<u16>);

pub(super) fn as_guest<T>(
    caller: &mut Caller<'_, T>,
    chars: &Rooted<ArrayRef>,
    string: &Rooted<StructRef>,
    result: Rooted<ArrayRef>,
    entries: Vec<Entry>,
) -> Result<Rooted<ArrayRef>> {
    if entries.is_empty() {
        return Ok(result);
    }
    let ty = string.ty(&*caller)?;
    let string = PayloadAllocator::new(&mut *caller, ty);
    let fields = entries
        .into_iter()
        .flat_map(|(key, value)| [key, value])
        .map(|text| java_string(caller, &string, chars, text))
        .collect::<Result<Vec<_>>>()?;
    let ty = result.ty(&*caller)?;
    let result = ArrayRefPre::new(&mut *caller, ty);
    ArrayRef::new_fixed(caller, &result, &fields)
}

pub(super) fn string_units<T>(caller: &mut Caller<'_, T>, value: &wasmtime::Val) -> Result<Vec<u16>> {
    let string = value
        .unwrap_anyref()
        .context("null stored property")?
        .unwrap_struct(&*caller)?;
    let text = string
        .payload_field(&mut *caller, 0)?
        .unwrap_anyref()
        .context("missing property contents")?
        .unwrap_array(&*caller)?;
    units(caller, &text)
}

fn unicode_escape(output: &mut Vec<u16>, unit: u16) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    output.extend([BACKSLASH, u16::from(b'u')]);
    output.extend([12, 8, 4, 0].map(|shift| u16::from(HEX[(unit >> shift & 15) as usize])));
}

fn escape(output: &mut Vec<u16>, text: &[u16], key: bool, unicode: bool) {
    for (index, &unit) in text.iter().enumerate() {
        let escaped = match unit {
            9 => Some(u16::from(b't')),
            10 => Some(u16::from(b'n')),
            13 => Some(u16::from(b'r')),
            12 => Some(u16::from(b'f')),
            33 | 35 | 58 | 61 | BACKSLASH => Some(unit),
            32 if key || index == 0 => Some(unit),
            _ => None,
        };
        if let Some(unit) = escaped {
            output.extend([BACKSLASH, unit]);
        } else if unicode && !(32..=126).contains(&unit) {
            unicode_escape(output, unit);
        } else {
            output.push(unit);
        }
    }
}

fn decode(bytes: &[u8], release: i32, encoding: Option<&str>) -> Result<Vec<u16>, i32> {
    if release >= 9 && !encoding.is_some_and(|value| value.eq_ignore_ascii_case("ISO-8859-1")) {
        match std::str::from_utf8(bytes) {
            Ok(text) => return Ok(text.encode_utf16().collect()),
            // The decoder can switch modes on malformed input during a read. A partial
            // sequence at EOF is reported when the decoder is finished.
            Err(error) if error.error_len().is_none() => {
                return Err((bytes.len() - error.valid_up_to()) as i32);
            }
            Err(error) if encoding.is_some_and(|value| value.eq_ignore_ascii_case("UTF-8")) => {
                return Err(error.error_len().expect("malformed UTF-8 sequence") as i32);
            }
            Err(_) => {}
        }
    }
    Ok(bytes.iter().map(|&unit| u16::from(unit)).collect())
}

const BACKSLASH: u16 = b'\\' as u16;

struct Lines {
    line: Vec<u16>,
    start: bool,
    continued: bool,
    comment: bool,
    skip_lf: bool,
    boundary: Option<u16>,
    modern: bool,
}

impl Lines {
    fn new(modern: bool) -> Self {
        Self {
            line: Vec::new(),
            start: true,
            continued: false,
            comment: false,
            skip_lf: false,
            boundary: None,
            modern,
        }
    }

    fn feed(&mut self, input: &[u16], eof: bool) -> (Vec<Entry>, bool) {
        let mut entries = Vec::new();
        if let Some(ending) = self.boundary.take()
            && !self.end_line(ending, eof, &mut entries)
        {
            return (entries, true);
        }
        let mut input = input.iter().copied().peekable();
        while let Some(unit) = input.next() {
            if std::mem::take(&mut self.skip_lf) && unit == 10 {
                continue;
            }
            let newline = matches!(unit, 10 | 13);
            if self.comment {
                if newline {
                    self.comment = false;
                    self.start = true;
                    self.continued = false;
                }
                continue;
            }
            if self.start {
                if space(unit) || (newline && !self.continued) {
                    continue;
                }
                if self.line.is_empty()
                    && (self.modern || !self.continued)
                    && matches!(unit, 35 | 33)
                {
                    self.comment = true;
                    continue;
                }
                self.start = false;
                self.continued = false;
            }
            if !newline {
                self.line.push(unit);
            } else if self.line.is_empty() {
                self.start = true;
            } else if input.peek().is_none() && !eof {
                // LineReader refills at this boundary before returning the line.
                self.boundary = Some(unit);
            } else if !self.end_line(unit, eof && input.peek().is_none(), &mut entries) {
                return (entries, true);
            }
        }
        let malformed = eof && !self.line.is_empty() && !self.end_line(10, true, &mut entries);
        (entries, malformed)
    }

    fn end_line(&mut self, ending: u16, eof: bool, entries: &mut Vec<Entry>) -> bool {
        let continued = self
            .line
            .iter()
            .rev()
            .take_while(|&&unit| unit == BACKSLASH)
            .count()
            % 2
            != 0;
        if continued {
            self.line.pop();
        }
        self.start = true;
        self.skip_lf = ending == 13;
        self.continued = continued && !eof;
        if self.continued {
            return true;
        }
        let Some(entry) = parse_entry(&self.line) else {
            return false;
        };
        entries.push(entry);
        self.line.clear();
        true
    }
}

fn parse_entry(line: &[u16]) -> Option<(Vec<u16>, Vec<u16>)> {
    let mut escaped = false;
    let separator = line.iter().position(|&unit| {
        let split = !escaped && (space(unit) || matches!(unit, 61 | 58));
        escaped = !escaped && unit == BACKSLASH;
        split
    });
    let (key, value) = match separator {
        Some(index) => {
            let value = trim_start(&line[index..]);
            let value = if matches!(value.first(), Some(61 | 58)) {
                trim_start(&value[1..])
            } else {
                value
            };
            (&line[..index], value)
        }
        None => (line, &[][..]),
    };
    Some((unescape(key)?, unescape(value)?))
}

fn unescape(text: &[u16]) -> Option<Vec<u16>> {
    let mut result = Vec::with_capacity(text.len());
    let mut chars = text.iter().copied();
    while let Some(unit) = chars.next() {
        if unit != BACKSLASH {
            result.push(unit);
            continue;
        }
        let decoded = match chars.next()? {
            116 => 9,
            110 => 10,
            114 => 13,
            102 => 12,
            117 => {
                let mut value = 0;
                for _ in 0..4 {
                    let digit = char::from_u32(u32::from(chars.next()?))?.to_digit(16)?;
                    value = value * 16 + digit as u16;
                }
                value
            }
            value => value,
        };
        result.push(decoded);
    }
    Some(result)
}

fn trim_start(text: &[u16]) -> &[u16] {
    let start = text
        .iter()
        .position(|&unit| !space(unit))
        .unwrap_or(text.len());
    &text[start..]
}

fn space(unit: u16) -> bool {
    matches!(unit, 9 | 12 | 32)
}

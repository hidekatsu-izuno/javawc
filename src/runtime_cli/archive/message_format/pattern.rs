//! Compiled Java MessageFormat patterns, with offsets measured in UTF-16 units.

use super::number::{Decimal, Style};
use crate::runtime_cli::archive::big_integer::digit;
use javawc::wasm::archive_runtime::message_format as abi;

const QUOTE: u16 = b'\'' as u16;
const OPEN: u16 = b'{' as u16;
const CLOSE: u16 = b'}' as u16;
const COMMA: u16 = b',' as u16;

#[derive(Debug)]
pub(super) struct Error {
    pub message: Vec<u16>,
    pub unsupported: bool,
}

impl Error {
    pub fn invalid(text: impl AsRef<str>) -> Self {
        Self {
            message: text.as_ref().encode_utf16().collect(),
            unsupported: false,
        }
    }

    fn unsupported(text: impl AsRef<str>) -> Self {
        Self {
            unsupported: true,
            ..Self::invalid(text)
        }
    }
}

pub(super) struct Program {
    pub parts: Vec<Part>,
    pub argument_count: usize,
}

pub(super) enum Part {
    Literal(Vec<u16>),
    Argument { index: usize, format: Format },
}

pub(super) enum Format {
    Plain,
    Number(Style),
    Choice(Choice),
}

impl Format {
    pub fn tag(&self) -> i32 {
        match self {
            Self::Plain => abi::PLAIN,
            Self::Number(_) => abi::NUMBER,
            Self::Choice(_) => abi::CHOICE,
        }
    }

    fn write_pattern(&self, result: &mut Vec<u16>) {
        match self {
            Self::Plain => {}
            Self::Number(style) => {
                result.extend(",number".encode_utf16());
                if let Some(style) = style.keyword() {
                    result.push(COMMA);
                    result.extend(style.encode_utf16());
                }
            }
            Self::Choice(choice) => {
                result.extend(",choice,".encode_utf16());
                result.extend_from_slice(&choice.pattern);
            }
        }
    }
}

impl Program {
    pub fn compile(pattern: &[u16], release: i32) -> Result<Self, Error> {
        let mut parts = Vec::new();
        let mut literal = Vec::new();
        let mut argument_count = 0;
        let mut cursor = 0;
        let mut quoted = false;
        while let Some(&unit) = pattern.get(cursor) {
            cursor += 1;
            if unit == QUOTE {
                if pattern.get(cursor) == Some(&QUOTE) {
                    literal.push(QUOTE);
                    cursor += 1;
                } else {
                    quoted = !quoted;
                }
            } else if unit == OPEN && !quoted {
                if !literal.is_empty() {
                    parts.push(Part::Literal(std::mem::take(&mut literal)));
                }
                let (element, consumed) = element(&pattern[cursor..], release)?;
                cursor += consumed;
                if let Some((index, format)) = element {
                    argument_count = argument_count.max(index + 1);
                    parts.push(Part::Argument { index, format });
                }
            } else {
                literal.push(unit);
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Literal(literal));
        }
        Ok(Self {
            parts,
            argument_count,
        })
    }

    pub fn pattern(&self) -> Vec<u16> {
        let mut result = Vec::new();
        for part in &self.parts {
            match part {
                Part::Literal(text) => quote_literal(text, &mut result),
                Part::Argument { index, format } => {
                    result.push(OPEN);
                    result.extend(index.to_string().encode_utf16());
                    format.write_pattern(&mut result);
                    result.push(CLOSE);
                }
            }
        }
        result
    }
}

fn quote_literal(text: &[u16], output: &mut Vec<u16>) {
    let mut quoted = false;
    for &unit in text {
        match unit {
            OPEN if !quoted => {
                quoted = true;
                output.push(QUOTE);
            }
            QUOTE => output.push(QUOTE),
            OPEN => {}
            _ if quoted => {
                quoted = false;
                output.push(QUOTE);
            }
            _ => {}
        }
        output.push(unit);
    }
    if quoted {
        output.push(QUOTE);
    }
}

fn element(input: &[u16], release: i32) -> Result<(Option<(usize, Format)>, usize), Error> {
    let mut segments: [Vec<u16>; 3] = std::array::from_fn(|_| Vec::new());
    let mut segment = 0;
    let mut braces = 0;
    let mut quoted = false;
    for (offset, &unit) in input.iter().enumerate() {
        if quoted {
            segments[segment].push(unit);
            if unit == QUOTE {
                quoted = false;
            }
            continue;
        }
        match unit {
            CLOSE if braces == 0 => {
                let [index, name, style] = segments;
                let index = argument_index(&index)?;
                return Ok((Some((index, format(&name, &style, release)?)), offset + 1));
            }
            COMMA if segment < 2 => {
                segment += 1;
                continue;
            }
            QUOTE => quoted = true,
            OPEN => braces += 1,
            CLOSE => braces -= 1,
            0x20 if segment == 1 && segments[1].is_empty() => continue,
            _ => {}
        }
        segments[segment].push(unit);
    }
    if braces != 0 {
        return Ok((None, input.len()));
    }
    Err(Error::invalid("Unmatched braces in the pattern."))
}

fn argument_index(text: &[u16]) -> Result<usize, Error> {
    let (sign, digits) = match text.split_first() {
        Some((&0x002b, digits)) => (1i64, digits),
        Some((&0x002d, digits)) => (-1i64, digits),
        _ => (1i64, text),
    };
    let parsed = (!digits.is_empty()).then_some(0i64).and_then(|zero| {
        digits.iter().try_fold(zero, |number, &unit| {
            let number = 10 * number + i64::from(digit(unit, 10)?);
            (number <= i64::from(i32::MAX) + i64::from(sign < 0)).then_some(number)
        })
    });
    let Some(index) = parsed.map(|number| number * sign) else {
        let mut error = Error::invalid("can't parse argument number: ");
        error.message.extend_from_slice(text);
        return Err(error);
    };
    if index < 0 {
        return Err(Error::invalid(format!("negative argument number: {index}")));
    }
    if index >= 10_000 {
        return Err(Error::invalid(format!(
            "{index} exceeds the ArgumentIndex implementation limit"
        )));
    }
    Ok(index as usize)
}

fn format(name: &[u16], style: &[u16], release: i32) -> Result<Format, Error> {
    let spelling = String::from_utf16_lossy(name);
    let style_text = String::from_utf16_lossy(style);
    let keyword = style_text.trim_ascii().to_ascii_lowercase();
    let name = spelling.trim_ascii().to_ascii_lowercase();
    match name.as_str() {
        "" => Ok(Format::Plain),
        "number" => Ok(Format::Number(match keyword.as_str() {
            "" => Style::Number,
            "integer" => Style::Integer,
            "currency" => Style::Currency,
            "percent" => Style::Percent,
            "compact_short" | "compact_long" if release >= 25 => {
                return Err(Error::unsupported(format!(
                    "Unsupported MessageFormat number style: {keyword}"
                )));
            }
            _ => Style::Custom(Box::new(Decimal::compile(&style_text)?), style_text),
        })),
        "choice" => Ok(Format::Choice(Choice::compile(style)?)),
        "date" | "time" => Err(Error::unsupported(format!(
            "Unsupported MessageFormat type: {spelling}"
        ))),
        "dtf_date" | "dtf_time" | "dtf_datetime" | "list" if release >= 25 => Err(
            Error::unsupported(format!("Unsupported MessageFormat type: {spelling}")),
        ),
        _ if release >= 25
            && (name.starts_with("iso_")
                || matches!(name.as_str(), "basic_iso_date" | "rfc_1123_date_time")) =>
        {
            Err(Error::unsupported(format!(
                "Unsupported MessageFormat type: {spelling}"
            )))
        }
        _ => Err(Error::invalid(format!("unknown format type: {spelling}"))),
    }
}

pub(super) struct Choice {
    pattern: Vec<u16>,
    arms: Vec<(f64, Vec<u16>)>,
}

impl Choice {
    fn compile(pattern: &[u16]) -> Result<Self, Error> {
        let mut arms = Vec::new();
        let mut limit = None;
        let mut text = Vec::new();
        let mut quoted = false;
        let mut input = pattern.iter().copied().peekable();
        while let Some(unit) = input.next() {
            match unit {
                QUOTE if input.peek() == Some(&QUOTE) => {
                    input.next();
                    text.push(QUOTE);
                }
                QUOTE => quoted = !quoted,
                0x0023 | 0x003c | 0x2264 if !quoted => {
                    let bound = String::from_utf16_lossy(&text);
                    let bound = match bound.trim() {
                        "∞" => f64::INFINITY,
                        "-∞" => f64::NEG_INFINITY,
                        value => value
                            .parse::<f64>()
                            .map_err(|_| Error::invalid("Choice Pattern incorrect"))?,
                    };
                    let bound = if unit == 0x003c && bound.is_finite() {
                        bound.next_up()
                    } else {
                        bound
                    };
                    if arms.last().is_some_and(|(previous, _)| bound <= *previous) {
                        return Err(Error::invalid(
                            "Incorrect order of intervals, must be in ascending order",
                        ));
                    }
                    limit = Some(bound);
                    text.clear();
                }
                0x007c if !quoted => {
                    if let Some(bound) = limit.take() {
                        arms.push((bound, std::mem::take(&mut text)));
                    } else {
                        text.clear();
                    }
                }
                _ => text.push(unit),
            }
        }
        if let Some(bound) = limit {
            arms.push((bound, text));
        }
        Ok(Self {
            pattern: pattern.to_vec(),
            arms,
        })
    }

    pub fn select(&self, value: f64) -> Option<&[u16]> {
        let position = self
            .arms
            .iter()
            .take_while(|(limit, _)| value >= *limit)
            .count();
        self.arms
            .get(position.saturating_sub(1))
            .map(|(_, text)| text.as_slice())
    }

    pub fn parse(&self, value: &[u16]) -> Option<(f64, usize)> {
        self.arms
            .iter()
            .filter(|(_, text)| !text.is_empty() && value.starts_with(text))
            .fold(None, |best, (value, text)| {
                if best.is_none_or(|(_, length)| text.len() > length) {
                    Some((*value, text.len()))
                } else {
                    best
                }
            })
    }
}

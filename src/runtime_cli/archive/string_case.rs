//! Versioned core Unicode casing. The host preserves the guest's UTF-16 units.

use javawc::wasm::archive_runtime::{Import, MODULE, string_case as abi};
use wasmtime::{Caller, Linker, Result, Rooted, StructRef, bail, ensure};

use super::{
    break_iterator::rules::Rules,
    http::{GuestArray, char_array, units},
    locale,
};

const DOT_ABOVE: u32 = 0x0307;
const CAPITAL_SIGMA: u32 = 0x03a3;
const COMBINING_ABOVE: u8 = 230;

type Record = [u8; 24];

pub(super) struct CaseData {
    release_index: usize,
    mappings: &'static [Record],
    properties: &'static [[u8; 8]],
    expansions: &'static [[u8; 2]],
}

const CASES: [&[u8]; 5] = [
    include_bytes!("../../runtime_data/case-mapping-8.bin"),
    include_bytes!("../../runtime_data/case-mapping-11.bin"),
    include_bytes!("../../runtime_data/case-mapping-17.bin"),
    include_bytes!("../../runtime_data/case-mapping-21.bin"),
    include_bytes!("../../runtime_data/case-mapping-25.bin"),
];

pub(super) fn release_index(release: i32) -> Result<usize> {
    Ok(match release {
        8 => 0,
        11 => 1,
        17 => 2,
        21 => 3,
        25 => 4,
        _ => bail!("case mapping for unsupported Java release {release}"),
    })
}

fn u32_at(record: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(
        record[offset..offset + 4]
            .try_into()
            .expect("OpenJDK case field"),
    )
}

impl CaseData {
    pub(super) fn load(release: i32) -> Result<Self> {
        let release_index = release_index(release)?;
        let data = CASES[release_index];
        let (mappings, rest) = data[8..].split_at(u32_at(data, 0) as usize * 24);
        let (properties, expansions) = rest.split_at(u32_at(data, 4) as usize * 8);
        Ok(Self {
            release_index,
            mappings: mappings.as_chunks::<24>().0,
            properties: properties.as_chunks::<8>().0,
            expansions: expansions.as_chunks::<2>().0,
        })
    }

    fn mapping(&self, code: u32) -> Option<&Record> {
        self.mappings
            .binary_search_by_key(&code, |record| u32_at(record, 0))
            .ok()
            .map(|index| &self.mappings[index])
    }

    pub(super) fn simple(&self, code: u32, operation: i32) -> u32 {
        let field = match operation {
            abi::LOWER => 4,
            abi::UPPER => 8,
            abi::TITLE => 12,
            _ => unreachable!("simple Java case mapping"),
        };
        if code < 128 {
            return match (operation, code) {
                (abi::LOWER, 65..=90) => code + 32,
                (abi::UPPER | abi::TITLE, 97..=122) => code - 32,
                _ => code,
            };
        }
        self.mapping(code)
            .map_or(code, |record| u32_at(record, field))
    }

    fn full(&self, code: u32, upper: bool) -> Mapping<'_> {
        if code < 128 {
            return Mapping::Point(self.simple(code, if upper { abi::UPPER } else { abi::LOWER }));
        }
        let Some(record) = self.mapping(code) else {
            return Mapping::Point(code);
        };
        let expansion = u32_at(record, if upper { 20 } else { 16 });
        if expansion == 0 {
            Mapping::Point(u32_at(record, if upper { 8 } else { 4 }))
        } else {
            let start = (expansion >> 4) as usize;
            Mapping::Expansion(&self.expansions[start..start + (expansion & 15) as usize])
        }
    }

    fn properties(&self, code: u32) -> u32 {
        if code > 0x10ffff {
            return 0;
        }
        let index = self
            .properties
            .partition_point(|record| u32_at(record, 0) <= code);
        u32_at(&self.properties[index - 1], 4)
    }

    fn combining(&self, code: u32) -> u8 {
        (self.properties(code) >> 8) as u8
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CharacterCase.name(),
        |value: i32, operation: i32, release: i32| {
            let data = CaseData::load(release)?;
            Ok(match operation {
                abi::LOWER | abi::UPPER | abi::TITLE => data.simple(value as u32, operation) as i32,
                abi::IS_LOWER => i32::from(data.properties(value as u32) & 1 != 0),
                abi::IS_UPPER => i32::from(data.properties(value as u32) & 2 != 0),
                abi::IS_TITLE => i32::from(data.properties(value as u32) & 4 != 0),
                _ => bail!("unknown Java Character case operation {operation}"),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChangeStringCase.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray,
         locale: Rooted<StructRef>,
         upper: i32,
         release: i32| {
            let input_text = units(&mut caller, &input)?;
            let language = locale::language(&mut caller, &locale)?;
            let data = CaseData::load(release)?;
            match change(&input_text, &language, upper != 0, &data) {
                Some(output) => char_array(&mut caller, &input, output).map(Some),
                None => Ok(None),
            }
        },
    )?;
    linker.func_wrap(MODULE, Import::CompareStringCase.name(), compare::<T>)?;
    Ok(())
}

enum Mapping<'a> {
    Point(u32),
    Expansion(&'a [[u8; 2]]),
    Special(&'static [u16]),
}

impl Mapping<'_> {
    fn append(self, output: &mut Vec<u16>) {
        match self {
            Self::Point(code) if code <= 0xffff => output.push(code as u16),
            Self::Point(code) => {
                let code = code - 0x10000;
                output.extend([0xd800 + (code >> 10) as u16, 0xdc00 + (code & 0x3ff) as u16]);
            }
            Self::Expansion(units) => output.extend(units.iter().copied().map(u16::from_be_bytes)),
            Self::Special(units) => output.extend_from_slice(units),
        }
    }
}

pub(super) fn change(
    text: &[u16],
    language: &str,
    upper: bool,
    data: &CaseData,
) -> Option<Vec<u16>> {
    let final_sigmas = if !upper && text.contains(&(CAPITAL_SIGMA as u16)) {
        final_sigmas(text, data, language == "th")
    } else {
        Vec::new()
    };
    let mut output = None;
    let mut index = 0;
    while index < text.len() {
        let (code, width) = point_at(text, index);
        let bracket = Context {
            text,
            index,
            after: index + width,
            data,
        };
        let mapped =
            if !upper && code == CAPITAL_SIGMA && final_sigmas.binary_search(&index).is_ok() {
                Mapping::Point(0x03c2)
            } else {
                special(language, upper, code, &bracket).unwrap_or_else(|| data.full(code, upper))
            };
        if !matches!(mapped, Mapping::Point(point) if point == code) || output.is_some() {
            let output = output.get_or_insert_with(|| {
                let mut output = Vec::with_capacity(text.len());
                output.extend_from_slice(&text[..index]);
                output
            });
            mapped.append(output);
        }
        index += width;
    }
    output
}

struct Context<'a> {
    text: &'a [u16],
    index: usize,
    after: usize,
    data: &'a CaseData,
}

impl Context<'_> {
    fn within_combining_sequence(&self, predicate: impl Fn(u32) -> bool, backwards: bool) -> bool {
        let mut index = if backwards { self.index } else { self.after };
        while if backwards {
            index > 0
        } else {
            index < self.text.len()
        } {
            let (code, width) = if backwards {
                point_before(self.text, index)
            } else {
                point_at(self.text, index)
            };
            if predicate(code) {
                return true;
            }
            if matches!(self.data.combining(code), 0 | COMBINING_ABOVE) {
                return false;
            }
            if backwards {
                index -= width;
            } else {
                index += width;
            }
        }
        false
    }

    fn more_above(&self) -> bool {
        let mut index = self.after;
        while index < self.text.len() {
            let (code, width) = point_at(self.text, index);
            match self.data.combining(code) {
                0 => return false,
                COMBINING_ABOVE => return true,
                _ => index += width,
            }
        }
        false
    }
}

fn special(
    language: &str,
    upper: bool,
    code: u32,
    context: &Context<'_>,
) -> Option<Mapping<'static>> {
    let result = match (language, upper, code) {
        ("tr" | "az", true, 0x0069) => Mapping::Point(0x0130),
        ("tr" | "az", false, 0x0130) => Mapping::Point(0x0069),
        ("tr" | "az", false, 0x0049)
            if !context.within_combining_sequence(|code| code == DOT_ABOVE, false) =>
        {
            Mapping::Point(0x0131)
        }
        ("tr" | "az", false, DOT_ABOVE)
            if context.within_combining_sequence(|code| code == 0x0049, true) =>
        {
            Mapping::Special(&[])
        }
        ("lt", true, DOT_ABOVE)
            if context.within_combining_sequence(
                |code| context.data.properties(code) & 16 != 0,
                true,
            ) =>
        {
            Mapping::Special(&[])
        }
        ("lt", false, 0x0049) if context.more_above() => Mapping::Special(&[0x0069, 0x0307]),
        ("lt", false, 0x004a) if context.more_above() => Mapping::Special(&[0x006a, 0x0307]),
        ("lt", false, 0x012e) if context.more_above() => Mapping::Special(&[0x012f, 0x0307]),
        ("lt", false, 0x00cc) => Mapping::Special(&[0x0069, 0x0307, 0x0300]),
        ("lt", false, 0x00cd) => Mapping::Special(&[0x0069, 0x0307, 0x0301]),
        ("lt", false, 0x0128) => Mapping::Special(&[0x0069, 0x0307, 0x0303]),
        _ => return None,
    };
    Some(result)
}

fn final_sigmas(text: &[u16], data: &CaseData, thai: bool) -> Vec<usize> {
    let rules = Rules::load(
        data.release_index,
        javawc::wasm::archive_runtime::break_iterator::WORD,
        thai,
    );
    let mut result = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let end = rules.next(text, start);
        let mut seen_cased = false;
        let mut candidate = None;
        while start < end {
            let (code, width) = point_at(text, start);
            if data.properties(code) & 8 != 0 {
                candidate = (seen_cased && code == CAPITAL_SIGMA).then_some(start);
                seen_cased = true;
            }
            start += width;
        }
        result.extend(candidate);
    }
    result
}

pub(super) fn point_at(text: &[u16], index: usize) -> (u32, usize) {
    let high = text[index];
    if (0xd800..=0xdbff).contains(&high)
        && let Some(&low) = text.get(index + 1)
        && (0xdc00..=0xdfff).contains(&low)
    {
        (supplementary(high, low), 2)
    } else {
        (u32::from(high), 1)
    }
}

fn point_before(text: &[u16], index: usize) -> (u32, usize) {
    let low = text[index - 1];
    if (0xdc00..=0xdfff).contains(&low) && index > 1 && (0xd800..=0xdbff).contains(&text[index - 2])
    {
        (supplementary(text[index - 2], low), 2)
    } else {
        (u32::from(low), 1)
    }
}

fn supplementary(high: u16, low: u16) -> u32 {
    0x10000 + (u32::from(high - 0xd800) << 10) + u32::from(low - 0xdc00)
}

fn compare<T>(
    mut caller: Caller<'_, T>,
    left: GuestArray,
    right: GuestArray,
    left_start: i32,
    right_start: i32,
    length: i32,
    release: i32,
    operation: i32,
) -> Result<i32> {
    ensure!(
        matches!(
            operation,
            abi::COMPARE | abi::EQUALS | abi::REGION_EXACT | abi::REGION_FOLD
        ),
        "unknown Java String comparison operation {operation}"
    );
    let left = units(&mut caller, &left)?;
    let right = units(&mut caller, &right)?;
    let originals = [left.as_slice(), right.as_slice()];
    let data = CaseData::load(release)?;
    if operation == abi::COMPARE || operation == abi::EQUALS {
        let order = compare_case(&left, &right, &data, release, originals);
        return Ok(if operation == abi::EQUALS {
            i32::from(order == 0)
        } else {
            order
        });
    }
    let end = i64::from(length);
    if left_start < 0
        || right_start < 0
        || i64::from(left_start) + end > left.len() as i64
        || i64::from(right_start) + end > right.len() as i64
    {
        return Ok(0);
    }
    if length <= 0 {
        return Ok(1);
    }
    let left = &left[left_start as usize..left_start as usize + length as usize];
    let right = &right[right_start as usize..right_start as usize + length as usize];
    Ok(i32::from(if operation == abi::REGION_EXACT {
        left == right
    } else {
        compare_case(left, right, &data, release, originals) == 0
    }))
}

fn compare_case(
    left: &[u16],
    right: &[u16],
    data: &CaseData,
    release: i32,
    originals: [&[u16]; 2],
) -> i32 {
    let folded = |code| data.simple(data.simple(code, abi::UPPER), abi::LOWER);
    let mut first = 0;
    let mut second = 0;
    let mut supplementary = None;
    while first < left.len() && second < right.len() {
        let (a, b) = (u32::from(left[first]), u32::from(right[second]));
        if a != b && folded(a) != folded(b) {
            let includes_surrogate =
                (0xd800..=0xdfff).contains(&a) || (0xd800..=0xdfff).contains(&b);
            let (a, b) = if release >= 17
                && includes_surrogate
                && *supplementary.get_or_insert_with(|| {
                    originals
                        .iter()
                        .all(|text| text.iter().any(|&unit| unit > 0xff))
                }) {
                (including(left, &mut first), including(right, &mut second))
            } else {
                (a, b)
            };
            let difference = folded(a) as i32 - folded(b) as i32;
            if difference != 0 {
                return difference;
            }
        }
        first += 1;
        second += 1;
    }
    left.len() as i32 - right.len() as i32
}

pub(super) fn insensitive_order(
    left: &[u16],
    right: &[u16],
    data: &CaseData,
    release: i32,
) -> std::cmp::Ordering {
    compare_case(left, right, data, release, [left, right]).cmp(&0)
}

fn including(text: &[u16], index: &mut usize) -> u32 {
    if (0xdc00..=0xdfff).contains(&text[*index]) {
        return point_before(text, *index + 1).0;
    }
    let (code, width) = point_at(text, *index);
    *index += width - 1;
    code
}

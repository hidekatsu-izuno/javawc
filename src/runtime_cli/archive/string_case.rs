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
    pub(super) release: i32,
    release_index: usize,
    index: &'static CaseIndex,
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
    javawc::java::JavaVersion::from_release_i32(release)
        .map(javawc::java::JavaVersion::index)
        .ok_or_else(|| wasmtime::format_err!("case mapping for unsupported Java release {release}"))
}

const fn u32_at(record: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        record[offset],
        record[offset + 1],
        record[offset + 2],
        record[offset + 3],
    ])
}

// All supported tables have their last change below U+20000. The const
// builder checks the bounds and ordering when the runtime is compiled.
const PAGES: usize = 0x20000 / 64;

struct Index {
    // Number of records before the page, including for empty pages.
    starts: [u16; PAGES],
    // Mask zero is shared by all empty pages.
    mask_ids: [u8; PAGES],
    masks: [u64; 256],
}

impl Index {
    const fn build<const N: usize>(records: &[[u8; N]]) -> Self {
        let mut index = Self {
            starts: [0; PAGES],
            mask_ids: [0; PAGES],
            masks: [0; 256],
        };
        assert!(records.len() <= u16::MAX as usize);
        let mut next_mask = 1;
        let mut i = 0;
        while i < records.len() {
            let code = u32_at(&records[i], 0) as usize;
            assert!(i == 0 || code > u32_at(&records[i - 1], 0) as usize);
            let page = code / 64;
            if index.mask_ids[page] == 0 {
                assert!(next_mask < index.masks.len());
                index.mask_ids[page] = next_mask as u8;
                next_mask += 1;
            }
            index.masks[index.mask_ids[page] as usize] |= 1 << (code % 64);
            i += 1;
        }
        let mut page = 1;
        while page < PAGES {
            let previous = index.masks[index.mask_ids[page - 1] as usize];
            index.starts[page] = index.starts[page - 1] + previous.count_ones() as u16;
            page += 1;
        }
        index
    }

    // Exact mappings need a set bit. Properties apply from a change point
    // through the last code point before the next change, even across pages.
    fn exact(&self, code: u32) -> Option<usize> {
        let page = code as usize / 64;
        let mask = self.masks[*self.mask_ids.get(page)? as usize];
        let bit = 1u64 << (code % 64);
        if mask & bit == 0 {
            return None;
        }
        Some(self.starts[page] as usize + (mask & (bit - 1)).count_ones() as usize)
    }

    fn through(&self, code: u32) -> usize {
        let page = code as usize / 64;
        let mask = self.masks[self.mask_ids[page] as usize];
        let through = u64::MAX >> (63 - code % 64);
        self.starts[page] as usize + (mask & through).count_ones() as usize
    }
}

struct CaseIndex {
    mappings: Index,
    properties: Index,
}

impl CaseIndex {
    const fn build(data: &[u8]) -> Self {
        let (_, data_records) = data.split_at(8);
        let (mappings, rest) = data_records.split_at(u32_at(data, 0) as usize * 24);
        let (properties, _) = rest.split_at(u32_at(data, 4) as usize * 8);
        assert!(u32_at(properties, 0) == 0 && u32_at(properties, properties.len() - 4) == 0);
        Self {
            mappings: Index::build(mappings.as_chunks::<24>().0),
            properties: Index::build(properties.as_chunks::<8>().0),
        }
    }
}

static INDEXES: [CaseIndex; 5] = [
    CaseIndex::build(CASES[0]),
    CaseIndex::build(CASES[1]),
    CaseIndex::build(CASES[2]),
    CaseIndex::build(CASES[3]),
    CaseIndex::build(CASES[4]),
];

impl CaseData {
    pub(super) fn load(release: i32) -> Result<Self> {
        let release_index = release_index(release)?;
        let data = CASES[release_index];
        let (mappings, rest) = data[8..].split_at(u32_at(data, 0) as usize * 24);
        let (properties, expansions) = rest.split_at(u32_at(data, 4) as usize * 8);
        Ok(Self {
            release,
            release_index,
            index: &INDEXES[release_index],
            mappings: mappings.as_chunks::<24>().0,
            properties: properties.as_chunks::<8>().0,
            expansions: expansions.as_chunks::<2>().0,
        })
    }

    fn mapping(&self, code: u32) -> Option<&Record> {
        self.index.mappings.exact(code).map(|i| &self.mappings[i])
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

    pub(super) fn properties(&self, code: u32) -> u32 {
        if code as usize >= PAGES * 64 {
            return 0;
        }
        let index = self.index.properties.through(code);
        u32_at(&self.properties[index - 1], 4)
    }

    pub(super) fn combining(&self, code: u32) -> u8 {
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
    // Turkish and Azeri can map ASCII I/i outside ASCII. For all other
    // locales an all-ASCII input needs neither context nor expansions.
    if !matches!(language, "tr" | "az") && text.iter().all(|&unit| unit < 128) {
        let start = if upper { b'a' } else { b'A' } as u16;
        let changes = |unit: u16| unit.wrapping_sub(start) < 26;
        let first = text.iter().position(|&unit| changes(unit))?;
        let mut output = text.to_vec();
        for unit in &mut output[first..] {
            if changes(*unit) {
                *unit ^= 0x20;
            }
        }
        return Some(output);
    }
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

pub(super) fn point_before(text: &[u16], index: usize) -> (u32, usize) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_change_preserves_identity_and_locale_exceptions() -> Result<()> {
        let data = CaseData::load(25)?;
        let ascii: Vec<u16> = (0..128).collect();
        for upper in [false, true] {
            let expected: Vec<_> = (0u8..128)
                .map(|c| {
                    u16::from(if upper {
                        c.to_ascii_uppercase()
                    } else {
                        c.to_ascii_lowercase()
                    })
                })
                .collect();
            assert_eq!(change(&ascii, "", upper, &data).unwrap(), expected);
            assert_eq!(change(&expected, "", upper, &data), None);
            assert_eq!(change(&[], "", upper, &data), None);
        }
        for language in ["tr", "az"] {
            assert_eq!(change(&[0x69], language, true, &data), Some(vec![0x130]));
            assert_eq!(change(&[0x49], language, false, &data), Some(vec![0x131]));
        }
        assert_eq!(
            change(&[0x49, 0x301], "lt", false, &data),
            Some(vec![0x69, 0x307, 0x301])
        );
        Ok(())
    }

    #[test]
    fn indexed_case_data_matches_every_record_and_gap() -> Result<()> {
        for release in [8, 11, 17, 21, 25] {
            let data = CaseData::load(release)?;
            // Walk the original sorted records independently of the page index.
            let mut mappings = data.mappings.iter().peekable();
            let mut changes = data.properties.iter().peekable();
            let mut flags = 0;
            for code in 0..=0x10ffff {
                let expected = mappings.next_if(|record| u32_at(*record, 0) == code);
                if let Some(change) = changes.next_if(|record| u32_at(*record, 0) == code) {
                    flags = u32_at(change, 4);
                }
                assert_eq!(data.mapping(code), expected, "Java {release}, U+{code:04X}");
                assert_eq!(data.properties(code), flags, "Java {release}, U+{code:04X}");
            }
            assert!(mappings.next().is_none() && changes.next().is_none());
            for code in [0x110000, i32::MAX as u32, u32::MAX] {
                assert_eq!(data.properties(code), 0);
                assert_eq!(data.simple(code, abi::UPPER), code);
            }
        }
        Ok(())
    }
}

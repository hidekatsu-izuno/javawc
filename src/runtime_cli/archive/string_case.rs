//! Versioned core Unicode casing. The host preserves the guest's UTF-16 units.

use javawc::wasm::archive_runtime::{Import, MODULE, string_case as abi};
use wasmtime::{Caller, Linker, Result, Rooted, StructRef, bail, ensure};

use super::{
    break_iterator::rules::Rules,
    http::{GuestArray, char_array, units},
    locale,
};

pub(super) use javawc::java::case_data::{CaseData, point_at, point_before, release_index};
use javawc::java::case_data::Mapping;

const DOT_ABOVE: u32 = 0x0307;
const CAPITAL_SIGMA: u32 = 0x03a3;
const COMBINING_ABOVE: u8 = 230;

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
}

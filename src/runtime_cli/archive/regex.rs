//! Java regex pattern programs and per-matcher state owned by the Rust runtime.

mod ascii;
mod canonical;
mod classes;
pub(super) mod dfa;
mod engine;
mod parse;
mod scanner;
mod unicode;

use regex::bytes::{CaptureLocations, Regex};
use std::{
    ops::Range,
    sync::{Arc, OnceLock, Weak},
};

use javawc::wasm::archive_runtime::{Import, MODULE, regex as abi};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, Val, bail,
    error::Context,
};

use super::{
    http::{GuestArray, char_array, char_array_from_slice, units},
    object::PayloadAllocator,
    string_case::point_at,
};
use engine::{Bounds, EndState, Program};

type Handle = Rooted<ExternRef>;

pub(super) struct CompleteMatch(Program);

impl CompleteMatch {
    pub fn new(
        source: &[u16],
        flags: i32,
        release: i32,
    ) -> std::result::Result<Self, (String, i32)> {
        Program::compile(source, flags, release)
            .map(Self)
            .map_err(|error| (error.message, error.index))
    }

    pub fn matches(&self, text: &[u16]) -> bool {
        if let Some(regex) = self
            .0
            .ascii
            .as_ref()
            .and_then(|key| key.get(ascii::Mode::Full, text.len()))
        {
            return regex.is_match(&ascii::project(text));
        }
        Matcher::new(text.len()).search(&self.0, text, abi::MATCHES, 0) == 1
    }
}

// Retain at most 128 KiB of UTF-16 plus a lazy 64 KiB ASCII view. Large inputs and mutable
// CharSequences continue to use a temporary bulk transfer for every step.
const MAX_CACHED_UNITS: usize = 64 * 1024;

struct Input {
    units: Vec<u16>,
    ascii: OnceLock<Vec<u8>>,
}

// End flags describe failed alternatives as well as the winning match.
// Retain the immutable inputs for the most recent operation until queried.
#[derive(Clone)]
struct Replay {
    program: Arc<Program>,
    input: Arc<Input>,
    at: usize,
    search: bool,
}

#[derive(Clone)]
struct Matcher {
    input: Option<Arc<Input>>,
    replay: Option<Replay>,
    captures: Option<(Weak<Regex>, CaptureLocations)>,
    first: i32,
    last: usize,
    previous: Option<usize>,
    append_position: usize,
    groups: Vec<i32>,
    from: usize,
    to: usize,
    anchoring: bool,
    transparent: bool,
    ends: EndState,
}

impl Matcher {
    fn new(length: usize) -> Self {
        Self {
            input: None,
            replay: None,
            captures: None,
            first: -1,
            last: 0,
            previous: None,
            append_position: 0,
            groups: Vec::new(),
            from: 0,
            to: length,
            anchoring: true,
            transparent: false,
            ends: EndState::default(),
        }
    }

    fn reset(&mut self, length: usize) {
        self.first = -1;
        self.last = 0;
        self.previous = None;
        self.append_position = 0;
        self.groups.clear();
        self.from = 0;
        self.to = length;
    }

    fn step(
        &mut self,
        program: &Arc<Program>,
        input: &Arc<Input>,
        operation: i32,
        index: i32,
    ) -> i32 {
        let text = &input.units;
        let search = operation == abi::FIND;
        let at = if search {
            self.last + usize::from(self.first == self.last as i32)
        } else {
            0
        };
        let mode = if search {
            ascii::Mode::Search
        } else {
            ascii::Mode::Full
        };
        if (search || operation == abi::MATCHES)
            && self.from == 0
            && self.to == text.len()
            && at <= self.to
            && self.anchoring
            && !self.transparent
            && let Some(regex) = program
                .ascii
                .as_ref()
                .and_then(|key| key.get(mode, text.len()))
        {
            let bytes = input.ascii.get_or_init(|| ascii::project(text));
            self.replay = Some(Replay {
                program: program.clone(),
                input: input.clone(),
                at,
                search,
            });
            self.ends = EndState::default();
            self.groups.clear();
            if program.groups == 0 {
                if search {
                    if let Some(hit) = regex.find_at(bytes, at) {
                        self.groups.extend([hit.start() as i32, hit.end() as i32]);
                    }
                } else if regex.is_match(bytes) {
                    self.groups.extend([0, bytes.len() as i32]);
                }
            } else {
                let key = Arc::downgrade(&regex);
                if self
                    .captures
                    .as_ref()
                    .is_none_or(|(old, _)| !old.ptr_eq(&key))
                {
                    self.captures = Some((key, regex.capture_locations()));
                }
                let (_, locations) = self.captures.as_mut().unwrap();
                if regex.captures_read_at(locations, bytes, at).is_some() {
                    for i in 0..=program.groups {
                        self.groups.extend(
                            locations
                                .get(i)
                                .map_or([-1, -1], |(a, b)| [a as i32, b as i32]),
                        );
                    }
                }
            }
            self.first = self.groups.first().copied().unwrap_or(-1);
            if self.first >= 0 {
                self.last = self.groups[1] as usize;
            }
            self.previous = Some(self.last);
            return i32::from(self.first >= 0);
        }
        self.search(program, text, operation, index)
    }

    fn resolve_ends(&mut self) {
        if let Some(replay) = self.replay.take() {
            let bounds = Bounds {
                from: 0,
                to: replay.input.units.len(),
                anchoring: true,
                transparent: false,
                previous: replay.at,
                last: replay.at,
            };
            replay.program.find(
                &replay.input.units,
                bounds,
                replay.at,
                replay.search,
                !replay.search,
                &mut self.ends,
            );
        }
    }

    fn search(&mut self, program: &Program, text: &[u16], operation: i32, index: i32) -> i32 {
        let at = match operation {
            abi::FIND => {
                let at = (self.last + usize::from(self.first == self.last as i32)).max(self.from);
                if at > self.to {
                    self.groups.clear();
                    return 0;
                }
                at
            }
            abi::FIND_AT => {
                if index < 0 || index as usize > text.len() {
                    return abi::BAD_INDEX;
                }
                self.reset(text.len());
                index as usize
            }
            abi::MATCHES | abi::LOOKING_AT => self.from,
            _ => return abi::BAD_INDEX,
        };
        if self.to > text.len() {
            return abi::BAD_INDEX;
        }
        self.replay = None;
        self.ends = EndState::default();
        let bounds = Bounds {
            from: self.from,
            to: self.to,
            anchoring: self.anchoring,
            transparent: self.transparent,
            previous: self.previous.unwrap_or(at),
            last: self.last,
        };
        let search = matches!(operation, abi::FIND | abi::FIND_AT);
        let result = program.find(
            text,
            bounds,
            at,
            search,
            operation == abi::MATCHES,
            &mut self.ends,
        );
        if let Some(groups) = result {
            self.first = groups[0];
            self.last = groups[1] as usize;
            self.groups = groups;
        } else {
            self.first = -1;
            self.groups.clear();
        }
        self.previous = Some(self.last);
        i32::from(self.first >= 0)
    }

    fn offsets(
        &self,
        program: &Program,
        operation: i32,
        group: i32,
        name: Option<&str>,
    ) -> (i32, i32) {
        if self.first < 0 {
            return (abi::UNMATCHED, -1);
        }
        let group = match operation {
            abi::WHOLE_MATCH => return (self.first, self.last as i32),
            abi::NAME => match name.and_then(|name| program.names.get(name)) {
                Some(&group) => group,
                None => return (abi::BAD_NAME, -1),
            },
            _ if (0..=program.groups as i32).contains(&group) => group as usize,
            _ => return (abi::BAD_INDEX, -1),
        };
        self.groups
            .get(2 * group..)
            .and_then(|slice| slice.first_chunk::<2>())
            .map_or((-1, -1), |&[start, end]| (start, end))
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::Runtime,
) -> Result<()> {
    dfa::link(linker, runtime)?;
    linker.func_wrap(
        MODULE,
        Import::RegexCompactMatch.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, a: i64, b: i64, c: i64| -> Result<i32> {
            let len = input.len(&caller)? as usize;
            if len > abi::compact::LIMIT && !abi::compact::variable(a) {
                return Ok(0);
            }
            let mut buffer = [0; abi::compact::LIMIT];
            let mut offset = 0;
            while offset < len {
                let count = (len - offset).min(buffer.len());
                let text = &mut buffer[..count];
                input.copy_i16_range_to_slice(&mut caller, offset as u32, text)?;
                let matched = if offset == 0 {
                    abi::compact::matches([a, b, c], text)
                } else {
                    abi::compact::matches_tail(a, text)
                };
                if !matched {
                    return Ok(0);
                }
                offset += count;
            }
            Ok(i32::from(len != 0))
        },
    )?;
    linker.func_wrap(MODULE, Import::RegexCompile.name(), compile::<T>)?;
    linker.func_wrap(
        MODULE,
        Import::RegexDiagnosticPattern.name(),
        |mut caller: Caller<'_, T>, pattern: GuestArray, release: i32| {
            let source = units(&mut caller, &pattern)?;
            if let Some(expanded) = canonical::rewrite(&source, release, true) {
                char_array_from_slice(&mut caller, &pattern, &expanded)
            } else {
                Ok(pattern)
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexState.name(),
        |mut caller: Caller<'_, T>, length: i32| {
            ExternRef::new(&mut caller, Matcher::new(length as usize))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexSnapshot.name(),
        |mut caller: Caller<'_, T>, state: Handle| {
            let mut copy = matcher(&caller, &state)?.clone();
            // MatchResult owns its own Java snapshot and cannot search again.
            copy.input = None;
            copy.replay = None;
            copy.captures = None;
            ExternRef::new(&mut caller, copy)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexStep.name(),
        |mut caller: Caller<'_, T>,
         pattern: Handle,
         state: Handle,
         input: GuestArray,
         operation: i32,
         index: i32|
         -> Result<i32> {
            let program = program(&caller, &pattern)?;
            let immutable = operation & abi::STRING_INPUT != 0;
            let operation = operation & !abi::STRING_INPUT;
            let cached = matcher_mut(&mut caller, &state)?.input.take();
            let input = if immutable && let Some(input) = cached {
                input
            } else {
                let text = units(&mut caller, &input)?;
                if !immutable || text.len() > MAX_CACHED_UNITS {
                    return Ok(
                        matcher_mut(&mut caller, &state)?.search(&program, &text, operation, index)
                    );
                }
                Arc::new(Input {
                    units: text,
                    ascii: OnceLock::new(),
                })
            };
            let state = matcher_mut(&mut caller, &state)?;
            let status = state.step(&program, &input, operation, index);
            state.input = Some(input);
            Ok(status)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexControl.name(),
        |mut caller: Caller<'_, T>,
         state: Handle,
         operation: i32,
         a: i32,
         b: i32,
         length: i32|
         -> Result<i32> {
            let state = matcher_mut(&mut caller, &state)?;
            match operation {
                abi::RESET => {
                    if a != 0 {
                        state.input = None;
                    }
                    state.reset(length as usize);
                }
                abi::REGION if a < 0 || b < a || b > length => return Ok(abi::BAD_INDEX),
                abi::REGION => {
                    state.reset(length as usize);
                    state.from = a as usize;
                    state.to = b as usize;
                }
                abi::USE_PATTERN => state.groups.clear(),
                abi::SET_ANCHORING => state.anchoring = a != 0,
                abi::SET_TRANSPARENT => state.transparent = a != 0,
                abi::COMMIT_APPEND => state.append_position = state.last,
                _ => bail!("unknown regex control {operation}"),
            }
            Ok(0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexProperty.name(),
        |mut caller: Caller<'_, T>,
         pattern: Handle,
         state: Handle,
         operation: i32|
         -> Result<i32> {
            if matches!(operation, abi::HIT_END | abi::REQUIRE_END) {
                matcher_mut(&mut caller, &state)?.resolve_ends();
            }
            let state = matcher(&caller, &state)?;
            Ok(match operation {
                abi::REGION_START => state.from as i32,
                abi::REGION_END => state.to as i32,
                abi::ANCHORING => i32::from(state.anchoring),
                abi::TRANSPARENT => i32::from(state.transparent),
                abi::HIT_END => i32::from(state.ends.hit),
                abi::REQUIRE_END => i32::from(state.ends.required),
                abi::HAS_MATCH => i32::from(state.first >= 0),
                abi::GROUP_COUNT => program(&caller, &pattern)?.groups as i32,
                _ => bail!("unknown regex query {operation}"),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegexOffsets.name(),
        |mut caller: Caller<'_, T>,
         pattern: Handle,
         state: Handle,
         name: Option<GuestArray>,
         operation: i32,
         group: i32|
         -> Result<(i32, i32)> {
            let name = name
                .map(|array| units(&mut caller, &array))
                .transpose()?
                .as_deref()
                .map(String::from_utf16_lossy);
            let regex = program(&caller, &pattern)?;
            Ok(matcher(&caller, &state)?.offsets(&regex, operation, group, name.as_deref()))
        },
    )?;
    linker.func_wrap(MODULE, Import::RegexNames.name(), names::<T>)?;
    linker.func_wrap(MODULE, Import::RegexReplace.name(), replace::<T>)?;
    linker.func_wrap(MODULE, Import::RegexQuote.name(), quote::<T>)?;
    linker.func_wrap(MODULE, Import::RegexSplit.name(), split::<T>)?;
    scanner::link(linker)
}

fn compile<T>(
    mut caller: Caller<'_, T>,
    pattern: GuestArray,
    flags: i32,
    release: i32,
) -> Result<(Option<Handle>, Option<GuestArray>, i32, i32)> {
    let source = units(&mut caller, &pattern)?;
    match Program::compile(&source, flags, release) {
        Ok(program) => {
            let effective = program.flags;
            Ok((
                Some(ExternRef::new(&mut caller, Arc::new(program))?),
                None,
                -1,
                effective,
            ))
        }
        Err(error) => Ok((
            None,
            Some(char_array(
                &mut caller,
                &pattern,
                error.message.encode_utf16(),
            )?),
            error.index,
            0,
        )),
    }
}

fn program<T>(caller: &Caller<'_, T>, handle: &Handle) -> Result<Arc<Program>> {
    handle
        .data(caller)?
        .and_then(|state| state.downcast_ref::<Arc<Program>>())
        .cloned()
        .context("invalid regex pattern")
}

fn matcher<'a, T>(caller: &'a Caller<'_, T>, handle: &'a Handle) -> Result<&'a Matcher> {
    handle
        .data(caller)?
        .and_then(|state| state.downcast_ref::<Matcher>())
        .context("invalid regex matcher")
}

fn matcher_mut<'a, T: 'static>(
    caller: &'a mut Caller<'_, T>,
    handle: &'a Handle,
) -> Result<&'a mut Matcher> {
    handle
        .data_mut(caller)?
        .and_then(|state| state.downcast_mut::<Matcher>())
        .context("invalid regex matcher")
}

fn replace<T: 'static>(
    mut caller: Caller<'_, T>,
    pattern: Handle,
    state: Handle,
    input: GuestArray,
    replacement: Option<GuestArray>,
    operation: i32,
) -> Result<(Option<GuestArray>, i32)> {
    let text = units(&mut caller, &input)?;
    let replacement = replacement
        .map(|array| units(&mut caller, &array))
        .transpose()?;
    let program = program(&caller, &pattern)?;
    let state = matcher_mut(&mut caller, &state)?;
    if operation == abi::APPEND_TAIL {
        let Some(tail) = text.get(state.append_position..) else {
            return Ok((None, abi::BAD_INDEX));
        };
        return Ok((Some(char_array_from_slice(&mut caller, &input, tail)?), 0));
    }
    let mut result = Vec::new();
    if operation == abi::APPEND_REPLACEMENT {
        if let Err(status) = append(&program, state, &text, replacement.as_deref(), &mut result) {
            return Ok((None, status));
        }
    } else {
        if operation == abi::REPLACE_FIRST && replacement.is_none() {
            return Ok((None, abi::NULL_REPLACEMENT));
        }
        state.reset(text.len());
        if state.search(&program, &text, abi::FIND, 0) != 1 {
            return Ok((None, 0));
        }
        loop {
            if let Err(status) = append(&program, state, &text, replacement.as_deref(), &mut result)
            {
                return Ok((None, status));
            }
            state.append_position = state.last;
            if operation == abi::REPLACE_FIRST || state.search(&program, &text, abi::FIND, 0) != 1 {
                break;
            }
        }
        result.extend_from_slice(&text[state.append_position..]);
    }
    Ok((Some(char_array(&mut caller, &input, result)?), 0))
}

fn append(
    program: &Program,
    state: &Matcher,
    text: &[u16],
    replacement: Option<&[u16]>,
    output: &mut Vec<u16>,
) -> std::result::Result<(), i32> {
    if state.first < 0 {
        return Err(abi::UNMATCHED);
    }
    let replacement = replacement.ok_or(abi::NULL_REPLACEMENT)?;
    let unmatched = text
        .get(state.append_position..state.first as usize)
        .ok_or(abi::BAD_INDEX)?;
    output.extend_from_slice(unmatched);
    substitute(program, state, text, replacement, output)?;
    Ok(())
}

fn substitute(
    program: &Program,
    state: &Matcher,
    text: &[u16],
    replacement: &[u16],
    output: &mut Vec<u16>,
) -> std::result::Result<(), i32> {
    let mut cursor = 0;
    while let Some(&unit) = replacement.get(cursor) {
        cursor += 1;
        let group = match unit {
            92 => {
                output.push(*replacement.get(cursor).ok_or(abi::BAD_REPLACEMENT)?);
                cursor += 1;
                continue;
            }
            36 if replacement.get(cursor) == Some(&123) => {
                cursor += 1;
                let start = cursor;
                while replacement
                    .get(cursor)
                    .is_some_and(|unit| matches!(unit, 48..=57 | 65..=90 | 97..=122))
                {
                    cursor += 1;
                }
                if replacement.get(cursor) != Some(&125) || start == cursor {
                    return Err(abi::BAD_REPLACEMENT);
                }
                let name = String::from_utf16_lossy(&replacement[start..cursor]);
                cursor += 1;
                *program.names.get(&name).ok_or(abi::BAD_NAME)?
            }
            36 => {
                let mut group = replacement
                    .get(cursor)
                    .filter(|&&unit| (48..=57).contains(&unit))
                    .ok_or(abi::BAD_REPLACEMENT)
                    .map(|unit| (unit - 48) as usize)?;
                cursor += 1;
                if group > program.groups {
                    return Err(abi::BAD_INDEX);
                }
                while let Some(unit) = replacement
                    .get(cursor)
                    .filter(|&&unit| (48..=57).contains(&unit))
                {
                    let candidate = group * 10 + (unit - 48) as usize;
                    if candidate > program.groups {
                        break;
                    }
                    cursor += 1;
                    group = candidate;
                }
                group
            }
            _ => {
                output.push(unit);
                continue;
            }
        };
        let (start, end) = state.offsets(program, abi::GROUP, group as i32, None);
        if start >= 0 {
            output.extend_from_slice(
                text.get(start as usize..end as usize)
                    .ok_or(abi::BAD_INDEX)?,
            );
        }
    }
    Ok(())
}

fn quote<T>(mut caller: Caller<'_, T>, input: GuestArray, operation: i32) -> Result<GuestArray> {
    let text = units(&mut caller, &input)?;
    let mut result = Vec::new();
    if operation == abi::QUOTE_REPLACEMENT {
        if text.iter().all(|unit| !matches!(unit, 36 | 92)) {
            return Ok(input);
        }
        for unit in text {
            if matches!(unit, 36 | 92) {
                result.push(92);
            }
            result.push(unit);
        }
    } else {
        result.extend([92, 81]);
        for (index, &unit) in text.iter().enumerate() {
            if unit == 92 && text.get(index + 1) == Some(&69) {
                result.extend([92, 69, 92, 92, 69, 92, 81]);
            } else if unit != 69 || index == 0 || text[index - 1] != 92 {
                result.push(unit);
            }
        }
        result.extend([92, 69]);
    }
    char_array(&mut caller, &input, result)
}

// Keep the actual capture numbers, including unnamed groups between named ones.
fn names<T>(
    mut caller: Caller<'_, T>,
    pattern: Handle,
    chars: GuestArray,
    array: GuestArray,
    string: Rooted<StructRef>,
) -> Result<GuestArray> {
    let regex = program(&caller, &pattern)?;
    let ty = string.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, ty);
    let length = regex.names.values().max().map_or(0, |last| last + 1);
    let mut results = vec![Val::AnyRef(None); length];
    for (name, index) in &regex.names {
        let units = char_array(&mut caller, &chars, name.encode_utf16())?;
        let string = PayloadAllocator::allocate(
            &mut caller,
            &allocator,
            &[Val::AnyRef(Some(units.to_anyref()))],
        )?;
        results[*index] = Val::AnyRef(Some(string.to_anyref()));
    }
    let template = array.ty(&caller)?;
    let array = ArrayRefPre::new(&mut caller, template);
    ArrayRef::new_fixed(&mut caller, &array, &results)
}

fn split<T>(
    mut caller: Caller<'_, T>,
    pattern: Handle,
    input: GuestArray,
    limit: i32,
    delimiters: i32,
    array: GuestArray,
    string: Rooted<StructRef>,
) -> Result<GuestArray> {
    let text = units(&mut caller, &input)?;
    let regex = program(&caller, &pattern)?;
    let ranges = if let Some(delimiter) = regex.literal_unit() {
        let matches = text
            .iter()
            .enumerate()
            .filter_map(|(index, &unit)| (unit == delimiter).then_some(index..index + 1));
        split_ranges(text.len(), matches, limit, delimiters != 0)
    } else if let Some(fast) = regex
        .ascii
        .as_ref()
        .and_then(|key| key.get(ascii::Mode::Search, text.len()))
    {
        let bytes = ascii::project(&text);
        split_ranges(
            text.len(),
            fast.find_iter(&bytes).map(|m| m.range()),
            limit,
            delimiters != 0,
        )
    } else {
        let mut matcher = Matcher::new(text.len());
        let matches = std::iter::from_fn(|| {
            (matcher.search(&regex, &text, abi::FIND, 0) == 1)
                .then(|| matcher.first as usize..matcher.last)
        });
        split_ranges(text.len(), matches, limit, delimiters != 0)
    };
    let string_type = string.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, string_type);
    let mut results = Vec::with_capacity(ranges.len());
    for range in ranges {
        let units = char_array_from_slice(&mut caller, &input, &text[range])?;
        let string = PayloadAllocator::allocate(
            &mut caller,
            &allocator,
            &[Val::AnyRef(Some(units.to_anyref()))],
        )?;
        results.push(Val::AnyRef(Some(string.to_anyref())));
    }
    let template = array.ty(&caller)?;
    let array = ArrayRefPre::new(&mut caller, template);
    ArrayRef::new_fixed(&mut caller, &array, &results)
}

fn split_ranges(
    length: usize,
    mut matches: impl Iterator<Item = Range<usize>>,
    limit: i32,
    delimiters: bool,
) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut cursor = 0;
    let mut elements = 0;
    while limit <= 0 || elements < limit - 1 {
        let Some(found) = matches.next() else {
            break;
        };
        if found.start == 0 && found.is_empty() && cursor == 0 {
            continue;
        }
        ranges.push(cursor..found.start);
        cursor = found.end;
        if delimiters {
            ranges.push(found);
        }
        elements += 1;
    }
    ranges.push(cursor..length);
    if limit == 0 && elements > 0 {
        while ranges.last().is_some_and(|range| range.is_empty()) {
            ranges.pop();
        }
    }
    ranges
}

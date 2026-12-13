use std::{collections::HashSet, sync::Mutex};

use javawc::wasm::archive_runtime::{self as abi, Import, string_tokenizer as op};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

use super::http::{GuestArray, units};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::StringTokenizerNew.name(),
        |mut caller: Caller<'_, T>,
         source: GuestArray,
         delimiters: Option<GuestArray>,
         keep: i32| {
            let source = units(&mut caller, &source)?;
            let delimiters = delimiter_set(&mut caller, delimiters)?;
            ExternRef::new(
                &mut caller,
                Mutex::new(Tokenizer {
                    source,
                    delimiters,
                    keep_delimiters: keep != 0,
                    position: 0,
                    lookahead: None,
                }),
            )
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StringTokenizerDelimiters.name(),
        |mut caller: Caller<'_, T>, handle: Rooted<ExternRef>, delimiters: Option<GuestArray>| {
            let delimiters = delimiter_set(&mut caller, delimiters)?;
            let mut tokenizer = state(&caller, &handle)?.lock().expect("string tokenizer");
            tokenizer.delimiters = delimiters;
            tokenizer.lookahead = None;
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::StringTokenizerScan.name(),
        |caller: Caller<'_, T>, handle: Rooted<ExternRef>, operation: i32| {
            Ok(state(&caller, &handle)?
                .lock()
                .expect("string tokenizer")
                .scan(operation))
        },
    )?;
    Ok(())
}

enum Delimiters {
    Single(u16),
    Ascii(u128),
    Small([u16; 4]),
    Unicode(HashSet<u32>),
}

fn delimiter_set<T>(
    caller: &mut Caller<'_, T>,
    delimiters: Option<GuestArray>,
) -> Result<Option<Delimiters>> {
    Ok(delimiters
        .map(|delimiters| units(caller, &delimiters))
        .transpose()?
        .map(|units| {
            if units.iter().all(|&c| c < 128) {
                let mask = units.iter().fold(0u128, |bits, &c| bits | (1u128 << c));
                return if mask.count_ones() == 1 {
                    Delimiters::Single(mask.trailing_zeros() as u16)
                } else {
                    Delimiters::Ascii(mask)
                };
            }
            // A small set of BMP delimiters needs neither hashing nor
            // decoding. Keep surrogate code units on the code-point path.
            if units.len() <= 4 && units.iter().all(|c| !(0xd800..=0xdfff).contains(c)) {
                if units.len() == 1 {
                    return Delimiters::Single(units[0]);
                }
                let mut small = [units[0]; 4];
                small[..units.len()].copy_from_slice(&units);
                return Delimiters::Small(small);
            }
            Delimiters::Unicode(
                char::decode_utf16(units)
                    .map(|point| {
                        point.map_or_else(|error| error.unpaired_surrogate().into(), u32::from)
                    })
                    .collect(),
            )
        }))
}

fn state<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: &Rooted<ExternRef>,
) -> Result<&'a Mutex<Tokenizer>> {
    handle
        .data(caller)?
        .and_then(|state| state.downcast_ref())
        .context("invalid StringTokenizer reference")
}

struct Tokenizer {
    source: Vec<u16>,
    delimiters: Option<Delimiters>,
    keep_delimiters: bool,
    position: usize,
    lookahead: Option<usize>,
}

impl Tokenizer {
    fn scan(&mut self, operation: i32) -> i64 {
        let length = self.source.len();
        if operation == op::COUNT && self.position == length {
            return 0;
        }
        let Some(delimiters) = &self.delimiters else {
            return op::NULL_DELIMITERS;
        };
        let delimiters = match delimiters {
            Delimiters::Single(c) => {
                let c = *c;
                return self.scan_units(operation, |unit| unit == c);
            }
            Delimiters::Ascii(mask) => {
                let mask = *mask;
                return self
                    .scan_units(operation, |unit| unit < 128 && mask & (1u128 << unit) != 0);
            }
            Delimiters::Small(chars) => {
                let chars = *chars;
                return self.scan_units(operation, |unit| chars.contains(&unit));
            }
            Delimiters::Unicode(set) => set,
        };
        let start = self
            .lookahead
            .unwrap_or_else(|| self.token_start(self.position, delimiters));
        match operation {
            op::HAS_NEXT => {
                self.lookahead = Some(start);
                i64::from(start < length)
            }
            op::NEXT => {
                self.lookahead = None;
                if start == length {
                    self.position = length;
                    return op::EXHAUSTED;
                }
                let end = self.token_end(start, delimiters);
                self.position = end;
                ((start as i64) << 32) | end as i64
            }
            op::COUNT => {
                let mut position = start;
                let mut count = 0;
                while position < length {
                    let end = self.token_end(position, delimiters);
                    position = self.token_start(end, delimiters);
                    count += 1;
                }
                count
            }
            _ => unreachable!("unknown StringTokenizer operation"),
        }
    }

    // These delimiters cannot split a surrogate pair. Index UTF-16 directly.
    fn scan_units(&mut self, operation: i32, delimiter: impl Fn(u16) -> bool) -> i64 {
        let mut start = self.lookahead.unwrap_or(self.position);
        if operation == op::COUNT {
            let mut count = 0;
            let mut in_token = false;
            for &unit in &self.source[start..] {
                let separator = delimiter(unit);
                count += i64::from(if separator {
                    self.keep_delimiters
                } else {
                    !in_token
                });
                in_token = !separator;
            }
            return count;
        }
        if !self.keep_delimiters && self.lookahead.is_none() {
            while start < self.source.len() && delimiter(self.source[start]) {
                start += 1;
            }
        }
        if operation == op::HAS_NEXT {
            self.lookahead = Some(start);
            return i64::from(start < self.source.len());
        }
        debug_assert_eq!(operation, op::NEXT);
        self.lookahead = None;
        self.position = start;
        if start == self.source.len() {
            return op::EXHAUSTED;
        }
        let mut end = start + 1;
        if !self.keep_delimiters || !delimiter(self.source[start]) {
            while end < self.source.len() && !delimiter(self.source[end]) {
                end += 1;
            }
        }
        self.position = end;
        ((start as i64) << 32) | end as i64
    }

    fn token_start(&self, mut position: usize, delimiters: &HashSet<u32>) -> usize {
        if !self.keep_delimiters {
            while position < self.source.len() {
                let (point, next) = self.code_point(position);
                if !delimiters.contains(&point) {
                    break;
                }
                position = next;
            }
        }
        position
    }

    fn token_end(&self, start: usize, delimiters: &HashSet<u32>) -> usize {
        let (point, mut position) = self.code_point(start);
        if self.keep_delimiters && delimiters.contains(&point) {
            return position;
        }
        while position < self.source.len() {
            let (point, next) = self.code_point(position);
            if delimiters.contains(&point) {
                break;
            }
            position = next;
        }
        position
    }

    fn code_point(&self, index: usize) -> (u32, usize) {
        let first = u32::from(self.source[index]);
        if (0xd800..=0xdbff).contains(&first)
            && let Some(&second) = self.source.get(index + 1)
            && (0xdc00..=0xdfff).contains(&second)
        {
            let point = 0x10000 + ((first - 0xd800) << 10) + (u32::from(second) - 0xdc00);
            return (point, index + 2);
        }
        (first, index + 1)
    }
}

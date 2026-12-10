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

fn delimiter_set<T>(
    caller: &mut Caller<'_, T>,
    delimiters: Option<GuestArray>,
) -> Result<Option<HashSet<u32>>> {
    Ok(delimiters
        .map(|delimiters| units(caller, &delimiters))
        .transpose()?
        .map(|units| {
            char::decode_utf16(units)
                .map(|point| {
                    point.map_or_else(|error| error.unpaired_surrogate().into(), u32::from)
                })
                .collect()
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
    delimiters: Option<HashSet<u32>>,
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

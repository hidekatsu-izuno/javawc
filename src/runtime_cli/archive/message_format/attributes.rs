//! Attribute spans use UTF-16 offsets. Field zero is MessageFormat.Field.ARGUMENT,
//! followed by the NumberFormat.Field ordinals shared with the Wasm side.
use super::*;
use std::sync::{Mutex, MutexGuard};

#[derive(Clone)]
struct Span {
    start: i32,
    end: i32,
    value: i32,
}

#[derive(Default)]
pub(in crate::runtime_cli::archive) struct Runs {
    fields: Vec<Vec<Span>>,
}

impl Runs {
    pub(in crate::runtime_cli::archive) fn add(
        &mut self,
        field: usize,
        start: i32,
        end: i32,
        value: i32,
    ) {
        if start >= end {
            return;
        }
        if self.fields.len() <= field {
            self.fields.resize_with(field + 1, Vec::new);
        }
        let spans = &mut self.fields[field];
        if let Some(last) = spans.last_mut()
            && last.end == start
            && last.value == value
        {
            last.end = end;
        } else {
            spans.push(Span { start, end, value });
        }
    }

    fn query(&self, pos: i32, len: i32, mask: i64) -> (i32, i32, i64, i32) {
        if pos == len {
            return (len, len, 0, -1);
        }
        let (mut start, mut end, mut active, mut argument) = (0, len, 0, -1);
        for (field, spans) in self.fields.iter().enumerate() {
            let bit = 1i64 << field;
            if mask & bit == 0 || spans.is_empty() {
                continue;
            }
            if pos < 0 {
                active |= bit;
                continue;
            }
            let i = spans.partition_point(|span| span.end <= pos);
            if i > 0 {
                start = start.max(spans[i - 1].end);
            }
            if let Some(span) = spans.get(i) {
                if pos < span.start {
                    end = end.min(span.start);
                } else {
                    start = start.max(span.start);
                    end = end.min(span.end);
                    active |= bit;
                    if field == 0 {
                        argument = span.value;
                    }
                }
            }
        }
        (start, end, active, argument)
    }
}

pub(in crate::runtime_cli::archive) fn runs<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: &'a Handle,
) -> Result<MutexGuard<'a, Runs>> {
    Ok(handle
        .data(caller)?
        .and_then(|v| v.downcast_ref::<Mutex<Runs>>())
        .context("invalid format runs")?
        .lock()
        .expect("format runs"))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::FormatMerge.name(),
        |caller: Caller<'_, T>, parent: Handle, child: Handle, base: i32| -> Result<()> {
            // The enclosing argument wins over nested message argument numbers.
            let fields = runs(&caller, &child)?.fields.clone();
            let mut result = runs(&caller, &parent)?;
            for (field, spans) in fields.into_iter().enumerate().skip(1) {
                for span in spans {
                    result.add(field, base + span.start, base + span.end, span.value);
                }
            }
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FormatRuns.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Mutex::new(Runs::default())),
    )?;
    linker.func_wrap(
        MODULE,
        Import::FormatArgument.name(),
        |caller: Caller<'_, T>, handle: Handle, index: i32, start: i32, end: i32| -> Result<()> {
            runs(&caller, &handle)?.add(0, start, end, index);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::FormatRange.name(),
        |caller: Caller<'_, T>, handle: Handle, pos: i32, len: i32, mask: i64| -> Result<_> {
            Ok(runs(&caller, &handle)?.query(pos, len, mask))
        },
    )?;
    Ok(())
}

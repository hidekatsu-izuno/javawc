//! One cursor per Java iterator. The table is shared with compare and key.
use super::*;
use javawc::wasm::archive_runtime::collation_cursor as op;
use std::sync::Mutex;
use wasmtime::ExternRef;

struct Cursor {
    table: Arc<Table>,
    source: Vec<u16>,
    mode: i32,
    orders: Vec<(u32, usize)>,
    begin: i32,
    position: usize,
    offset: usize,
    reverse_marker: bool,
}

impl Cursor {
    fn seek(&mut self, offset: usize) {
        self.reverse_marker = false;
        self.position = if offset == 0 {
            0
        } else {
            self.orders.partition_point(|&(_, end)| end <= offset)
        };
        self.offset = self.position.checked_sub(1).map_or(0, |i| self.orders[i].1);
    }

    fn apply(&mut self, operation: i32, value: i32, strength: i32, mode: i32) -> i32 {
        if self.mode != mode {
            self.orders = collation::ordered_offsets(&self.table, &self.source, mode);
            self.mode = mode;
            self.seek(self.offset);
        }
        if self.reverse_marker && matches!(operation, op::NEXT | op::PREVIOUS) {
            self.reverse_marker = false;
            // OpenJDK shifts the pending UNMAPPEDCHARVALUE left by 16.
            return 0;
        }
        let mask = match strength {
            0 => 0xffff0000,
            1 => 0xffffff00,
            _ => u32::MAX,
        };
        match operation {
            op::NEXT => {
                let Some(&(weight, end)) = self.orders.get(self.position) else {
                    return -1;
                };
                self.position += 1;
                self.offset = end;
                (weight & mask) as i32
            }
            op::PREVIOUS => {
                if self.position == 0 {
                    return -1;
                }
                self.position -= 1;
                let (weight, end) = self.orders[self.position];
                if self
                    .orders
                    .get(self.position + 1)
                    .is_none_or(|entry| entry.1 != end)
                {
                    let mut start = self.position;
                    while start > 0 && self.orders[start - 1].1 == end {
                        start -= 1;
                    }
                    self.offset = start.checked_sub(1).map_or(0, |i| self.orders[i].1);
                    // Backward traversal emits an unmapped scalar followed by
                    // a marker, unlike the forward UTF-16 weight sequence.
                    if self.orders[start].0 == 0x7fff0000 && start < self.position {
                        let high = self.orders[start + 1].0 >> 16;
                        let low = self.orders[self.position].0 >> 16;
                        self.position = start;
                        self.reverse_marker = true;
                        if (0xd800..=0xdbff).contains(&high) && (0xdc00..=0xdfff).contains(&low) {
                            return (0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00)) as i32;
                        }
                        return high as i32;
                    }
                }
                (weight & mask) as i32
            }
            op::RESET => {
                self.seek(0);
                0
            }
            op::GET => self.begin + self.offset as i32,
            op::SET => {
                let Some(offset) = value
                    .checked_sub(self.begin)
                    .map(|n| n as usize)
                    .filter(|&n| n <= self.source.len())
                else {
                    return -1;
                };
                self.seek(offset);
                0
            }
            op::MAX => self
                .table
                .expansions
                .iter()
                .filter(|seq| seq.last() == Some(&(value as u32)))
                .map(Vec::len)
                .max()
                .unwrap_or(1) as i32,
            _ => -1,
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    let cursor = |mut caller: Caller<'_, T>,
                  array: GuestArray,
                  begin: i32,
                  id: i32,
                  mode: i32,
                  release: i32,
                  custom: Option<Handle>|
     -> Result<_> {
        let table = resolve(&caller, id, release, custom)?;
        let source = units(&mut caller, &array)?;
        let orders = collation::ordered_offsets(&table, &source, mode);
        ExternRef::new(
            &mut caller,
            Mutex::new(Cursor {
                table,
                source,
                mode,
                orders,
                begin,
                position: 0,
                offset: 0,
                reverse_marker: false,
            }),
        )
    };
    linker.func_wrap(MODULE, Import::CollationCursorWithRules.name(), cursor)?;
    linker.func_wrap(
        MODULE,
        Import::CollationCursor.name(),
        move |caller: Caller<'_, T>,
              array: GuestArray,
              begin: i32,
              id: i32,
              mode: i32,
              release: i32| cursor(caller, array, begin, id, mode, release, None),
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollationMove.name(),
        |caller: Caller<'_, T>,
         handle: Rooted<ExternRef>,
         operation: i32,
         value: i32,
         strength: i32,
         mode: i32|
         -> Result<i32> {
            let cursor = crate::runtime_cli::archive::host_ref::<Mutex<Cursor>, _>(
                &caller,
                &handle,
                "invalid collation cursor",
            )?;
            let mut cursor = cursor
                .lock()
                .map_err(|_| wasmtime::Error::msg("invalid collation cursor state"))?;
            Ok(cursor.apply(operation, value, strength, mode))
        },
    )?;
    Ok(())
}

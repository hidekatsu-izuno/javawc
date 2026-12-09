//! Store-owned performance counters and the HotSpot PerfData 2.0 layout.

use std::{collections::HashSet, time::Instant};

use wasmtime::{Result, ensure};

use super::{Memory, Region};

const CAPACITY: i64 = 32 * 1024;
const PROLOGUE_SIZE: usize = 32;
const ENTRY_HEADER_SIZE: usize = 20;
const INVALID_COUNTER: i64 = -1;

pub(super) struct PerfData {
    start: Instant,
    base: i64,
    used: usize,
    overflow: i32,
    entries: i32,
    names: HashSet<Vec<u8>>,
}

impl Default for PerfData {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            base: 0,
            used: PROLOGUE_SIZE,
            overflow: 0,
            entries: 0,
            names: HashSet::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct CounterName {
    pub address: i64,
    pub bytes: i64,
    pub utf16: i32,
}

#[derive(Clone, Copy)]
struct Counter<'a> {
    variability: i32,
    units: i32,
    data_type: u8,
    capacity: usize,
    initial: &'a [u8],
}

impl Memory {
    pub(super) fn perf_ticks(&self) -> i64 {
        i64::try_from(self.perf_data.start.elapsed().as_nanos()).unwrap_or(i64::MAX)
    }

    pub(super) fn perf_attach(&mut self) -> Result<i64> {
        if self.perf_data.base != 0 {
            return Ok(self.perf_data.base);
        }
        let base = self.allocate_region(CAPACITY, Region::Performance);
        if base != 0 {
            // The magic is big-endian. The remaining numbers are little-endian.
            let mut prologue = [0; PROLOGUE_SIZE];
            prologue[..8].copy_from_slice(&[0xca, 0xfe, 0xc0, 0xc0, 1, 2, 0, 1]);
            let header_size = (PROLOGUE_SIZE as i32).to_le_bytes();
            prologue[8..12].copy_from_slice(&header_size);
            prologue[24..28].copy_from_slice(&header_size);
            self.write_bytes(base, &prologue)?;
            self.perf_data.base = base;
        }
        Ok(base)
    }

    pub(super) fn perf_create_long(
        &mut self,
        name: CounterName,
        variability: i32,
        units: i32,
        value: i64,
    ) -> Result<i64> {
        if !(1..=3).contains(&variability) || !(1..=6).contains(&units) {
            return Ok(INVALID_COUNTER);
        }
        let name = self.read_perf_name(name)?;
        self.create_perf_counter(
            name,
            Counter {
                variability,
                units,
                data_type: b'J',
                capacity: 8,
                initial: &value.to_le_bytes(),
            },
        )
    }

    pub(super) fn perf_create_bytes(
        &mut self,
        name: CounterName,
        variability: i32,
        units: i32,
        length: i32,
        capacity: i32,
    ) -> Result<i64> {
        if !matches!(variability, 1 | 3) || units != 5 || length < 0 || capacity < 1 {
            return Ok(INVALID_COUNTER);
        }
        let value_addr = name
            .address
            .checked_add(name.bytes)
            .ok_or_else(|| wasmtime::Error::msg("performance counter input address overflow"))?;
        let name = self.read_perf_name(name)?;
        let copy_length = i64::from(length.min(capacity - 1));
        let initial = self.with_bytes(value_addr, copy_length, |bytes| {
            let end = bytes
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len());
            Ok(bytes[..end].to_vec())
        })?;
        self.create_perf_counter(
            name,
            Counter {
                variability,
                units,
                data_type: b'B',
                capacity: capacity as usize,
                initial: &initial,
            },
        )
    }

    fn read_perf_name(&self, name: CounterName) -> Result<Vec<u8>> {
        ensure!(
            matches!(name.utf16, 0 | 1),
            "invalid performance counter name encoding"
        );
        ensure!(
            name.utf16 == 0 || name.bytes % 2 == 0,
            "incomplete UTF-16 name"
        );
        self.with_bytes(name.address, name.bytes, |bytes| {
            let mut encoded = Vec::with_capacity(bytes.len());
            if name.utf16 == 0 {
                for &byte in bytes {
                    encode_unit(u16::from(byte), &mut encoded);
                }
            } else {
                for pair in bytes.chunks_exact(2) {
                    encode_unit(u16::from_le_bytes([pair[0], pair[1]]), &mut encoded);
                }
            }
            Ok(encoded)
        })
    }

    fn create_perf_counter(&mut self, name: Vec<u8>, counter: Counter<'_>) -> Result<i64> {
        if name.is_empty() || self.perf_data.names.contains(&name) {
            return Ok(INVALID_COUNTER);
        }
        let width = if counter.data_type == b'J' { 8 } else { 1 };
        let Some(data_offset) =
            (ENTRY_HEADER_SIZE + name.len() + 1).checked_next_multiple_of(width)
        else {
            return Ok(0);
        };
        let Some(entry_size) = data_offset
            .checked_add(counter.capacity)
            .and_then(|end| end.checked_next_multiple_of(8))
        else {
            return Ok(0);
        };
        let Ok(entry_size_wire) = i32::try_from(entry_size) else {
            return Ok(0);
        };
        let base = self.perf_attach()?;
        let next = self.perf_data.used + entry_size;
        let address = if base != 0 && next <= CAPACITY as usize {
            let entry = base + self.perf_data.used as i64;
            let value = entry + data_offset as i64;
            let mut header = [0; ENTRY_HEADER_SIZE];
            header[0..4].copy_from_slice(&entry_size_wire.to_le_bytes());
            header[4..8].copy_from_slice(&(ENTRY_HEADER_SIZE as i32).to_le_bytes());
            if counter.data_type == b'B' {
                header[8..12].copy_from_slice(&(counter.capacity as i32).to_le_bytes());
            }
            header[12] = counter.data_type;
            header[13] = u8::from(name.starts_with(b"java.") || name.starts_with(b"com.sun."));
            header[14] = counter.units as u8;
            header[15] = counter.variability as u8;
            header[16..20].copy_from_slice(&(data_offset as i32).to_le_bytes());
            self.write_bytes(entry, &header)?;
            self.write_bytes(entry + ENTRY_HEADER_SIZE as i64, &name)?;
            self.write_bytes(value, counter.initial)?;
            self.perf_data.used = next;
            self.perf_data.entries += 1;
            self.write_bytes(base + 8, &(next as i32).to_le_bytes())?;
            self.write_bytes(base + 28, &self.perf_data.entries.to_le_bytes())?;
            value
        } else {
            // The counter stays usable after the published region fills up.
            let value = self.allocate_region(counter.capacity as i64, Region::Performance);
            if value == 0 {
                return Ok(0);
            }
            self.write_bytes(value, counter.initial)?;
            self.perf_data.overflow = self.perf_data.overflow.saturating_add(entry_size_wire);
            if base != 0 {
                self.write_bytes(base + 12, &self.perf_data.overflow.to_le_bytes())?;
            }
            value
        };
        if base != 0 {
            self.write_bytes(base + 16, &self.perf_ticks().to_le_bytes())?;
        }
        self.perf_data.names.insert(name);
        Ok(address)
    }
}

fn encode_unit(unit: u16, output: &mut Vec<u8>) {
    // Like JNI, encode UTF-16 code units independently and reserve zero as the terminator.
    match unit {
        1..=0x7f => output.push(unit as u8),
        0..=0x7ff => output.extend([0xc0 | (unit >> 6) as u8, 0x80 | (unit & 0x3f) as u8]),
        _ => output.extend([
            0xe0 | (unit >> 12) as u8,
            0x80 | ((unit >> 6) & 0x3f) as u8,
            0x80 | (unit & 0x3f) as u8,
        ]),
    }
}

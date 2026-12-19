//! Bound the amount of decoded data held across a guest array transfer.
use super::*;

pub enum Destination {
    New,
    Existing,
}

pub enum Transfer {
    Parts(Bytes, Vec<Bytes>),
    Blocks(Blocks),
}

pub struct Blocks {
    records: Arc<Mutex<Records>>,
    key: i64,
    index: usize,
    start: usize,
    end: usize,
    scratch: Vec<u8>,
    plain: Bytes,
    validated: bool,
}

impl Store {
    pub fn transfer(
        &self,
        key: i64,
        start: usize,
        len: usize,
        dest: Destination,
    ) -> Result<Transfer> {
        if len > CACHE
            && let Some(mut blocks) = self.blocks(key, start, len)?
        {
            if matches!(dest, Destination::Existing) {
                // Java can observe the destination even after a failure. Check
                // every record before allowing the first write. The second
                // pass uses the same immutable input and preallocated scratch.
                let index = blocks.index;
                while blocks.next_chunk()?.is_some() {}
                blocks.index = index;
                blocks.start = start;
                blocks.validated = true;
            }
            return Ok(Transfer::Blocks(blocks));
        }
        let (first, rest) = self.parts(key, start, len)?;
        Ok(Transfer::Parts(first, rest))
    }

    fn blocks(&self, key: i64, start: usize, len: usize) -> Result<Option<Blocks>> {
        let records = super::lock_unpoisoned(&self.records);
        let entries = records.tables.get(&key).context("unknown resource table")?;
        let end = start.checked_add(len).context("resource range overflow")?;
        ensure!(
            end <= entries.last().map_or(0, |p| p.0),
            "invalid resource range"
        );
        let index = entries.partition_point(|&(n, _)| n <= start);
        let last = entries.partition_point(|&(n, _)| n < end);
        let mut capacity = 0;
        for &(_, id) in &entries[index..=last] {
            let record = &records.blocks[id];
            // Class generation and other plans can fail or allocate on a
            // second pass. Keep their original all-or-nothing path.
            if record.kind & !COMPRESSED != RAW {
                return Ok(None);
            }
            ensure!(record.size == record.length, "invalid raw resource length");
            if record.kind & COMPRESSED != 0 {
                capacity = capacity.max(record.size);
            }
        }
        Ok(Some(Blocks {
            records: self.records.clone(),
            key,
            index,
            start,
            end,
            scratch: vec![0; capacity],
            plain: Bytes::new(),
            validated: false,
        }))
    }
}

impl Blocks {
    // Drop the records lock before the caller accesses Wasmtime. Registered
    // tables are immutable, and subsequent registrations only append blocks.
    pub fn next_chunk(&mut self) -> Result<Option<&[u8]>> {
        if self.start == self.end {
            return Ok(None);
        }
        let mut records = super::lock_unpoisoned(&self.records);
        let (limit, id) = records.tables[&self.key][self.index];
        let record = &mut records.blocks[id];
        let bytes = if record.kind == RAW {
            self.plain = record.data.clone();
            self.plain.as_ref()
        } else {
            let output = &mut self.scratch[..record.size];
            let size = block::decompress_to_buffer(&record.data, Some(record.size as i32), output)?;
            ensure!(size == record.size, "incorrect LZ4 output size");
            &*output
        };
        if !self.validated && !record.verified {
            ensure!(
                checksum(bytes) == record.crc,
                "incompatible or damaged resource record"
            );
            if record.kind == RAW {
                record.verified = true;
            }
        }
        let from = self.start - (limit - record.size);
        let n = limit.min(self.end) - self.start;
        self.index += 1;
        self.start += n;
        Ok(Some(&bytes[from..from + n]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Result<(Store, i64, Vec<u8>)> {
        let mut builder = Builder::default();
        let mut payload = Payload::default();
        let mut data = b"start".to_vec();
        payload.bytes(&mut builder, &data)?;
        for i in 0..18u8 {
            let bytes = vec![i; BLOCK];
            payload.bytes(&mut builder, &bytes)?;
            data.extend(bytes);
        }
        payload.bytes(&mut builder, b"end")?;
        data.extend(b"end");
        let key = payload.finish(&mut builder)?;
        let mut store = Store::default();
        store.register(&builder.finish()?.unwrap())?;
        Ok((store, key, data))
    }

    #[test]
    fn large_ranges_use_one_scratch_block_and_leave_cache_alone() -> Result<()> {
        let (store, key, data) = sample()?;
        for dest in [Destination::Existing, Destination::New] {
            let Transfer::Blocks(mut blocks) = store.transfer(key, 2, data.len() - 4, dest)? else {
                panic!("expected a bounded transfer");
            };
            assert_eq!(blocks.scratch.len(), BLOCK);
            let mut pos = 2;
            while let Some(part) = blocks.next_chunk()? {
                assert_eq!(part, &data[pos..pos + part.len()]);
                pos += part.len();
            }
            assert_eq!(pos, data.len() - 2);
        }
        assert_eq!(store.records.lock().unwrap().retained, 0);
        assert!(
            store
                .transfer(key, 10, data.len(), Destination::New)
                .is_err()
        );
        assert!(
            store
                .transfer(key, usize::MAX, data.len(), Destination::Existing)
                .is_err()
        );
        assert!(matches!(
            store.transfer(key, 0, 5, Destination::Existing)?,
            Transfer::Parts(..)
        ));
        Ok(())
    }

    #[test]
    fn late_corruption_stops_existing_transfer_before_first_write() -> Result<()> {
        let (store, key, data) = sample()?;
        store.records.lock().unwrap().blocks[18].crc ^= 1;
        assert!(
            store
                .transfer(key, 0, data.len(), Destination::Existing)
                .is_err()
        );
        let Transfer::Blocks(mut blocks) = store.transfer(key, 0, data.len(), Destination::New)?
        else {
            panic!("expected a bounded transfer");
        };
        assert_eq!(blocks.next_chunk()?, Some(&b"start"[..]));
        for _ in 0..17 {
            assert_eq!(blocks.next_chunk()?.unwrap().len(), BLOCK);
        }
        assert!(blocks.next_chunk().is_err());
        let boundary = 5 + 17 * BLOCK;
        assert_eq!(store.window(key, boundary - 2, 4096)?, [16; 2][..]);
        assert!(store.window(key, boundary, 1).is_err());
        assert_eq!(store.window(key, 0, 2)?, &b"st"[..]);
        assert!(store.window(key, data.len(), 1).is_err());
        Ok(())
    }
}

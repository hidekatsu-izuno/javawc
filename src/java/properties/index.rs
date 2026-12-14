//! Immutable, sorted property table. Offsets are byte positions. Values
//! end at the next key, or at the end of the table for the last entry.
use super::Entry;
use std::cmp::Ordering;

pub fn encode(entries: impl IntoIterator<Item = Entry>) -> Option<Vec<u8>> {
    let mut entries: Vec<_> = entries.into_iter().collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let latin = entries
        .iter()
        .all(|(key, value)| key.iter().chain(value).all(|&c| c <= 255));
    let mut data = vec![u8::from(latin)];
    data.extend_from_slice(&u32::try_from(entries.len()).ok()?.to_le_bytes());
    data.resize(5usize.checked_add(entries.len().checked_mul(4)?)?, 0);
    for (i, (key, value)) in entries.into_iter().enumerate() {
        let offset = u32::try_from(data.len()).ok()?;
        data[5 + 4 * i..9 + 4 * i].copy_from_slice(&offset.to_le_bytes());
        data.extend_from_slice(&u16::try_from(key.len()).ok()?.to_le_bytes());
        let text = key.into_iter().chain(value);
        if latin {
            data.extend(text.map(|c| c as u8));
        } else {
            data.extend(text.flat_map(u16::to_le_bytes));
        }
    }
    i32::try_from(data.len()).ok()?;
    Some(data)
}

// No UTF-8 conversion: UTF-16 keys, including isolated surrogates, compare
// by Java code unit. Only the selected value needs a buffer.
pub fn find(data: &[u8], key: &[u16]) -> Option<Vec<u16>> {
    let latin = *data.first()? == 1;
    let word =
        |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let count = word(1)?;
    let index = data.get(5..)?.get(..count.checked_mul(4)?)?;
    let offset = |i: usize| {
        if i == count {
            Some(data.len())
        } else {
            Some(u32::from_le_bytes(index.get(i * 4..i * 4 + 4)?.try_into().ok()?) as usize)
        }
    };
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = data.get(offset(mid)?..offset(mid + 1)?)?;
        let (width, text) = entry.split_first_chunk::<2>()?;
        let len = usize::from(u16::from_le_bytes(*width));
        let (name, value) = text.split_at_checked(if latin { len } else { 2 * len })?;
        let wide = |pair: &[u8]| u16::from_le_bytes([pair[0], pair[1]]);
        let order = if latin {
            name.iter().copied().map(u16::from).cmp(key.iter().copied())
        } else {
            name.chunks_exact(2).map(wide).cmp(key.iter().copied())
        };
        match order {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal if latin => {
                return Some(value.iter().copied().map(u16::from).collect());
            }
            Ordering::Equal if value.len() % 2 == 0 => {
                return Some(value.chunks_exact(2).map(wide).collect());
            }
            Ordering::Equal => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lookup() {
        for last in [255, 0xd800, 0xffff] {
            let items = vec![
                (vec![last], vec![last]),
                (vec![], vec![0]),
                (vec![1], vec![]),
            ];
            let table = encode(items.clone()).unwrap();
            for (key, value) in items {
                assert_eq!(find(&table, &key), Some(value));
            }
            assert_eq!(find(&table, &[1, 2]), None);
            for i in 0..table.len() {
                let _ = find(&table[..i], &[1]);
            }
        }
    }
}

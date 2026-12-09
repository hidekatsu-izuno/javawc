//! Thai dictionary trie and segmentation of runs identified by the rule table.

use std::collections::HashSet;

use super::{
    point_at,
    rules::{Rules, category},
};

pub(super) struct Dictionary {
    bmp_index: &'static [[u8; 2]],
    bmp: &'static [u8],
    supplementary: &'static [[u8; 4]],
    columns: usize,
    rows: &'static [[u8; 2]],
    bitmap_index: &'static [[u8; 2]],
    bitmap: &'static [[u8; 4]],
    shifts: &'static [u8],
    states: &'static [[u8; 2]],
}

impl Dictionary {
    pub fn load() -> Self {
        const DATA: &[u8] =
            include_bytes!("../../../runtime_data/break-iterator/thai-dictionary.bin");
        let (version, data) = DATA.split_first_chunk::<4>().unwrap();
        assert_eq!(u32::from_be_bytes(*version), 1, "Thai dictionary version");
        let (length, mut data) = data.split_first_chunk::<4>().unwrap();
        assert_eq!(u32::from_be_bytes(*length) as usize, data.len());
        let bmp_index = table(&mut data);
        let bmp = table::<1>(&mut data).as_flattened();
        let (dimensions, reminder) = data.split_first_chunk::<8>().unwrap();
        let columns = u32::from_be_bytes(dimensions.as_chunks::<4>().0[0]) as usize;
        data = reminder;
        Self {
            bmp_index,
            bmp,
            columns,
            rows: table(&mut data),
            bitmap_index: table(&mut data),
            bitmap: table(&mut data),
            shifts: table::<1>(&mut data).as_flattened(),
            states: table(&mut data),
            supplementary: table(&mut data),
        }
    }

    fn next_state(&self, row: usize, column: usize) -> i16 {
        let bitmap_index = i16::from_be_bytes(self.bitmap_index[row]);
        let present = if bitmap_index < 0 {
            column == usize::from(bitmap_index.unsigned_abs())
        } else {
            let bits = u32::from_be_bytes(self.bitmap[bitmap_index as usize + column / 32]);
            bits & (1 << (column % 32)) != 0
        };
        if !present {
            return 0;
        }
        let physical = usize::from(u16::from_be_bytes(self.rows[row])) * self.columns;
        let shifted = column.wrapping_add_signed(isize::from(self.shifts[row] as i8));
        i16::from_be_bytes(self.states[physical + shifted])
    }

    pub fn subdivide(
        &self,
        rules: &Rules,
        text: &[u16],
        start: usize,
        end: usize,
        output: &mut Vec<usize>,
    ) {
        let mut cursor = start;
        while cursor < end {
            let (point, width) = point_at(text, cursor);
            if rules.is_dictionary_character(point) {
                break;
            }
            cursor += width;
        }
        let mut chosen = Vec::new();
        let mut choices = Vec::new();
        let mut rejected = HashSet::new();
        let mut farthest = cursor;
        let mut best = None;
        let mut state = 0;
        loop {
            if self.next_state(state, 0) == -1 {
                choices.push(cursor);
            }
            let (point, width) = if cursor < text.len() {
                point_at(text, cursor)
            } else {
                (0xffff, 0)
            };
            let column = category(self.bmp_index, self.bmp, self.supplementary, point);
            let next = self.next_state(state, usize::from(column));
            if next == -1 {
                chosen.push(cursor);
                break;
            }
            state = next as usize;
            if state != 0 && cursor < end {
                cursor += width;
                continue;
            }
            if cursor > farthest {
                farthest = cursor;
                best = Some(chosen.clone());
            }
            while choices
                .last()
                .is_some_and(|position| rejected.contains(position))
            {
                choices.pop();
            }
            if let Some(retry) = choices.pop() {
                while chosen.last().is_some_and(|&position| position > retry) {
                    rejected.insert(chosen.pop().unwrap());
                }
                chosen.push(retry);
                cursor = retry;
            } else if let Some(best) = &best {
                if farthest >= end {
                    break;
                }
                chosen.clone_from(best);
                cursor = farthest + 1;
            } else {
                if cursor != start && chosen.last() != Some(&cursor) {
                    chosen.push(cursor);
                }
                cursor += width;
                chosen.push(cursor);
            }
            if cursor >= end {
                break;
            }
        }
        chosen.pop();
        output.extend(chosen);
        output.push(end);
    }
}

fn table<const WIDTH: usize>(bytes: &mut &'static [u8]) -> &'static [[u8; WIDTH]] {
    let (length, data) = bytes.split_first_chunk::<4>().unwrap();
    let (table, rest) = data.split_at(u32::from_be_bytes(*length) as usize * WIDTH);
    *bytes = rest;
    table.as_chunks().0
}

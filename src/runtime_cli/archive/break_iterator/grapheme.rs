//! Extended grapheme boundaries using the selected JDK's Unicode data.

use super::super::string_case::point_at;

const TYPES: usize = 15;
const ZWJ: u8 = 5;
const REGIONAL_INDICATOR: u8 = 6;
const PICTOGRAPHIC: u8 = 14;
const CONSONANT: u8 = 0x10;
const LINKER: u8 = 0x20;
const EXTEND: u8 = 0x40;

pub(in crate::runtime_cli::archive) struct Grapheme {
    rules: &'static [u8],
    types: usize,
    ranges: &'static [[u8; 4]],
}

impl Grapheme {
    pub fn new(release: i32) -> Self {
        const JDK_21: &[u8] =
            include_bytes!("../../../runtime_data/break-iterator/grapheme-21.bin");
        const JDK_25: &[u8] =
            include_bytes!("../../../runtime_data/break-iterator/grapheme-25.bin");
        const JDK_11: &[u8] =
            include_bytes!("../../../runtime_data/break-iterator/grapheme-11.bin");
        const JDK_17: &[u8] =
            include_bytes!("../../../runtime_data/break-iterator/grapheme-17.bin");
        let source = match release {
            11 => JDK_11,
            17 => JDK_17,
            21 => JDK_21,
            _ => JDK_25,
        };
        let types = if release == 11 { 13 } else { TYPES };
        let (rules, ranges) = source.split_at(types * types);
        Self {
            rules,
            types,
            ranges: ranges.as_chunks().0,
        }
    }

    fn flags(&self, point: u32) -> u8 {
        let at = self
            .ranges
            .partition_point(|entry| u32::from_be_bytes(*entry) >> 8 <= point);
        self.ranges[at - 1][3]
    }

    pub fn next(&self, text: &[u16], start: usize) -> usize {
        let (point, width) = point_at(text, start);
        let mut flags = self.flags(point);
        let mut left = flags & 15;
        let mut cursor = start + width;
        let pictographic = left == PICTOGRAPHIC;
        let mut indicators = usize::from(left == REGIONAL_INDICATOR);
        while cursor < text.len() {
            let (point, width) = point_at(text, cursor);
            let next = self.flags(point);
            let right = next & 15;
            if flags & CONSONANT != 0
                && let Some(end) = self.conjunct_end(text, cursor)
            {
                cursor = end;
                continue;
            }
            let emoji = pictographic && left == ZWJ && right == PICTOGRAPHIC;
            let flag = self.types == TYPES
                && indicators % 2 == 1
                && left == REGIONAL_INDICATOR
                && right == REGIONAL_INDICATOR;
            if !emoji
                && !flag
                && self.rules[usize::from(left) * self.types + usize::from(right)] != 0
            {
                break;
            }
            indicators += usize::from(right == REGIONAL_INDICATOR);
            flags = next;
            left = right;
            cursor += width;
        }
        cursor
    }

    fn conjunct_end(&self, text: &[u16], mut cursor: usize) -> Option<usize> {
        let mut linked = false;
        while cursor < text.len() {
            let (point, width) = point_at(text, cursor);
            let flags = self.flags(point);
            cursor += width;
            if flags & LINKER != 0 {
                linked = true;
            } else if flags & CONSONANT != 0 {
                return linked.then_some(cursor);
            } else if flags & EXTEND == 0 {
                break;
            }
        }
        None
    }
}

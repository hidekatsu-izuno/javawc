//! Extended grapheme boundaries using the selected JDK's Unicode data.

use super::case_data::point_at;

const TYPES: usize = 15;
const GRAPHEME_EXTEND: u8 = 4;
const ZWJ: u8 = 5;
const REGIONAL_INDICATOR: u8 = 6;
const PICTOGRAPHIC: u8 = 14;
const CONSONANT: u8 = 0x10;
const LINKER: u8 = 0x20;
const EXTEND: u8 = 0x40;

pub struct Grapheme {
    rules: &'static [u8],
    types: usize,
    root: &'static [u16; 0x110000 / 4096],
}

include!(concat!(env!("OUT_DIR"), "/grapheme_data.rs"));

impl Grapheme {
    pub fn new(release: i32) -> Self {
        grapheme_data(release)
    }

    fn flags(&self, point: u32) -> u8 {
        // point_at always returns a Unicode code point, including lone surrogates.
        let code = point as usize;
        let group = self.root[code >> 12] as usize;
        let page = GROUPS[group][(code >> 8) & 15] as usize;
        let block = PAGES[page][(code >> 4) & 15] as usize;
        BLOCKS[block][code & 15]
    }

    pub fn boundaries<'a>(&'a self, text: &'a [u16]) -> impl Iterator<Item = usize> + 'a {
        let mut start = 0;
        let mut lookahead = None;
        std::iter::from_fn(move || {
            if start == text.len() {
                return None;
            }
            start = self.scan(text, start, &mut lookahead);
            Some(start)
        })
    }

    pub fn next(&self, text: &[u16], start: usize) -> usize {
        self.scan(text, start, &mut None)
    }

    pub fn needs_context(&self, left: u32, right: u32) -> bool {
        let next = self.flags(right);
        next & CONSONANT != 0
            || matches!(
                (self.flags(left) & 15, next & 15),
                (REGIONAL_INDICATOR, REGIONAL_INDICATOR) | (ZWJ, PICTOGRAPHIC)
            )
    }

    pub fn pair_boundary(&self, left: u32, right: u32) -> bool {
        let row = usize::from(self.flags(left) & 15);
        let column = usize::from(self.flags(right) & 15);
        self.rules[row * self.types + column] != 0
    }

    fn scan(&self, text: &[u16], start: usize, lookahead: &mut Option<(u8, usize)>) -> usize {
        // BreakIterator walks adjacent clusters. The regex engine can start at
        // arbitrary positions, so its single-step calls carry no lookahead.
        let (mut flags, width) = lookahead.take().unwrap_or_else(|| {
            let (point, width) = point_at(text, start);
            (self.flags(point), width)
        });
        let mut left = flags & 15;
        let mut cursor = start + width;
        let mut pictographic = left == PICTOGRAPHIC;
        let mut emoji_joiner = false;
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
            let emoji = emoji_joiner && right == PICTOGRAPHIC;
            let flag = self.types == TYPES
                && indicators % 2 == 1
                && left == REGIONAL_INDICATOR
                && right == REGIONAL_INDICATOR;
            if !emoji
                && !flag
                && self.rules[usize::from(left) * self.types + usize::from(right)] != 0
            {
                *lookahead = Some((next, width));
                break;
            }
            // GB11 requires Extended_Pictographic Extend* immediately before
            // the ZWJ. A second ZWJ or a spacing mark breaks that prefix.
            emoji_joiner = pictographic && right == ZWJ;
            if right != GRAPHEME_EXTEND {
                pictographic = right == PICTOGRAPHIC;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_flags_match_all_jdk_ranges_and_rules() {
        for (release, bytes) in [
            (
                11,
                include_bytes!("../runtime_data/break-iterator/grapheme-11.bin").as_slice(),
            ),
            (
                17,
                include_bytes!("../runtime_data/break-iterator/grapheme-17.bin").as_slice(),
            ),
            (
                21,
                include_bytes!("../runtime_data/break-iterator/grapheme-21.bin").as_slice(),
            ),
            (
                25,
                include_bytes!("../runtime_data/break-iterator/grapheme-25.bin").as_slice(),
            ),
        ] {
            let grapheme = Grapheme::new(release);
            let types = if release == 11 { 13 } else { 15 };
            let (rules, ranges) = bytes.split_at(types * types);
            assert_eq!(grapheme.rules, rules);
            let mut ranges = ranges.as_chunks::<4>().0.iter().peekable();
            let mut expected = 0;
            for point in 0..=0x10ffff {
                if let Some(entry) =
                    ranges.next_if(|entry| u32::from_be_bytes(**entry) >> 8 == point)
                {
                    expected = entry[3];
                }
                assert_eq!(
                    grapheme.flags(point),
                    if release >= 21 && matches!(point, 0x11720 | 0x11721) {
                        0
                    } else {
                        expected
                    },
                    "Java {release} U+{point:04X}"
                );
            }
            assert!(ranges.next().is_none());
        }
    }

    #[test]
    fn consecutive_boundaries_match_independent_steps() {
        let mut text: Vec<_> = "e\u{301}🇯🇵🇺👩‍💻क्ष\r\n日本語".encode_utf16().collect();
        text.extend([0xd800, 65, 0xdc00]);
        for release in [11, 17, 21, 25] {
            let rules = Grapheme::new(release);
            assert_eq!(rules.boundaries(&[]).next(), None);
            let mut start = 0;
            for end in rules.boundaries(&text) {
                assert_eq!(end, rules.next(&text, start));
                assert!(end > start);
                start = end;
            }
            assert_eq!(start, text.len());
        }
    }
}

//! OpenJDK's rule tables for word, line, sentence, and legacy character breaks.

use super::super::string_case::point_at;
use javawc::wasm::archive_runtime::break_iterator as abi;

const BMP_BLOCKS: usize = 512;
const BMP_BLOCK_BITS: usize = 7;
const IGNORE: u8 = u8::MAX;

pub(in crate::runtime_cli::archive) struct Rules {
    states: &'static [[u8; 2]],
    accepting: &'static [u8],
    lookahead: &'static [u8],
    bmp_index: &'static [[u8; 2]],
    bmp: &'static [u8],
    supplementary: &'static [[u8; 4]],
    dictionary_categories: &'static [u8],
    categories: usize,
    pub checksum: i64,
}

impl Rules {
    pub fn load(release_index: usize, kind: i32, thai: bool) -> Self {
        const ROOT: [&[u8]; 5] = [
            include_bytes!("../../../runtime_data/word-break-8.bin"),
            include_bytes!("../../../runtime_data/word-break-11.bin"),
            include_bytes!("../../../runtime_data/word-break-17.bin"),
            include_bytes!("../../../runtime_data/word-break-21.bin"),
            include_bytes!("../../../runtime_data/word-break-25.bin"),
        ];
        const THAI: [&[u8]; 5] = [
            include_bytes!("../../../runtime_data/word-break-th-8.bin"),
            include_bytes!("../../../runtime_data/word-break-th-11.bin"),
            include_bytes!("../../../runtime_data/word-break-th-17.bin"),
            include_bytes!("../../../runtime_data/word-break-th-21.bin"),
            include_bytes!("../../../runtime_data/word-break-th-25.bin"),
        ];
        const CHARACTER: [&[u8]; 3] = [
            include_bytes!("../../../runtime_data/break-iterator/character-8.bin"),
            include_bytes!("../../../runtime_data/break-iterator/character-11.bin"),
            include_bytes!("../../../runtime_data/break-iterator/character-17.bin"),
        ];
        macro_rules! tables {
            ($stem:literal) => {
                [
                    include_bytes!(concat!(
                        "../../../runtime_data/break-iterator/",
                        $stem,
                        "-8.bin"
                    )),
                    include_bytes!(concat!(
                        "../../../runtime_data/break-iterator/",
                        $stem,
                        "-11.bin"
                    )),
                    include_bytes!(concat!(
                        "../../../runtime_data/break-iterator/",
                        $stem,
                        "-17.bin"
                    )),
                    include_bytes!(concat!(
                        "../../../runtime_data/break-iterator/",
                        $stem,
                        "-21.bin"
                    )),
                    include_bytes!(concat!(
                        "../../../runtime_data/break-iterator/",
                        $stem,
                        "-25.bin"
                    )),
                ]
            };
        }
        const LINE: [&[u8]; 5] = tables!("line");
        const THAI_LINE: [&[u8]; 5] = tables!("line-th");
        const SENTENCE: [&[u8]; 5] = tables!("sentence");
        let data = match kind {
            abi::CHARACTER => CHARACTER[release_index],
            abi::WORD if thai => THAI[release_index],
            abi::WORD => ROOT[release_index],
            abi::LINE if thai => THAI_LINE[release_index],
            abi::LINE => LINE[release_index],
            abi::SENTENCE => SENTENCE[release_index],
            _ => unreachable!("validated break iterator kind"),
        };
        assert_eq!(&data[..8], b"BIdata\0\x01", "break resource version");
        let (lengths, _) = data[12..40].as_chunks::<4>();
        let count = |index: usize| u32::from_be_bytes(lengths[index]) as usize;
        let (states, rest) = data[48..].split_at(count(0) * 2);
        let rest = &rest[count(1) * 2..];
        let (accepting, rest) = rest.split_at(count(2));
        let (lookahead, rest) = rest.split_at(count(3));
        let (bmp_index, rest) = rest.split_at(BMP_BLOCKS * 2);
        let (bmp, rest) = rest.split_at(count(4));
        let (supplementary, dictionary_categories) = rest.split_at(count(5) * 4);
        Self {
            states: states.as_chunks::<2>().0,
            accepting,
            lookahead,
            bmp_index: bmp_index.as_chunks::<2>().0,
            bmp,
            supplementary: supplementary.as_chunks::<4>().0,
            dictionary_categories,
            categories: count(0) / count(2),
            checksum: i64::from_be_bytes(data[40..48].try_into().unwrap()),
        }
    }

    fn category(&self, code: u32) -> u8 {
        category(self.bmp_index, self.bmp, self.supplementary, code)
    }

    fn is_dictionary_category(&self, category: u8) -> bool {
        self.dictionary_categories
            .get(usize::from(category))
            .is_some_and(|&flag| flag != 0)
    }

    pub(super) fn is_dictionary_character(&self, code: u32) -> bool {
        self.is_dictionary_category(self.category(code))
    }

    pub fn next(&self, text: &[u16], begin: usize) -> usize {
        self.scan(text, begin).0
    }

    pub(super) fn scan(&self, text: &[u16], begin: usize) -> (usize, usize) {
        let mut cursor = begin;
        let mut boundary = begin + point_at(text, begin).1;
        let mut dictionary_chars = 0;
        let mut pending = None;
        let mut state = 1;
        while cursor < text.len() && state != 0 {
            let (code, width) = point_at(text, cursor);
            if code == 0xffff {
                break;
            }
            cursor += width;
            let category = self.category(code);
            if category != IGNORE {
                dictionary_chars += usize::from(self.is_dictionary_category(category));
                let index = state * self.categories + usize::from(category);
                state = usize::from(u16::from_be_bytes(self.states[index]));
            }
            if self.lookahead[state] != 0 {
                if self.accepting[state] == 0 {
                    pending = Some(cursor);
                } else if let Some(pending) = pending {
                    boundary = pending;
                }
            } else if self.accepting[state] != 0 {
                boundary = cursor;
            }
        }
        let boundary = if pending == Some(text.len()) {
            text.len()
        } else {
            boundary
        };
        (boundary, dictionary_chars)
    }
}

pub(super) fn category(
    bmp_index: &[[u8; 2]],
    bmp: &[u8],
    supplementary: &[[u8; 4]],
    code: u32,
) -> u8 {
    if code <= 0xffff {
        let block = code as usize >> BMP_BLOCK_BITS;
        let offset = code as usize & ((1 << BMP_BLOCK_BITS) - 1);
        bmp[usize::from(u16::from_be_bytes(bmp_index[block])) + offset]
    } else {
        let index = supplementary.partition_point(|entry| u32::from_be_bytes(*entry) >> 8 <= code);
        supplementary[index - 1][3]
    }
}

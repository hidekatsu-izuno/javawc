//! Stateless OpenJDK DoubleByte, EUC-JP and GB18030 codecs. The generated runs contain only
//! positions verified against the corresponding encoding_rs mapping.
#[path = "hkscs.rs"]
pub mod hkscs;
#[path = "ibm948.rs"]
mod ibm948;
#[path = "jis0213.rs"]
pub mod jis0213;
#[path = "johab.rs"]
mod johab;
#[path = "taiwan.rs"]
mod taiwan;
use std::sync::{LazyLock, OnceLock};
pub const EUC_TW: i32 = 529;
pub const IBM964: i32 = 530;

pub const BASE: i32 = 256;
pub const IBM970_8: i32 = 501;
pub const IBM970: i32 = 502;
pub const IBM1383_8: i32 = 503;
pub const IBM1383: i32 = 504;
const IBM942: i32 = 505;
const IBM943: i32 = 506;
const IBM949: i32 = 507;
pub const JIS0208: i32 = 508;
pub const JIS0208_8: i32 = 509;
pub const JIS0212: i32 = 510;
pub const JIS0212_8: i32 = 511;
pub const fn jis(kind: i32) -> bool {
    kind >= JIS0208 && kind <= JIS0212_8
}
// These IBM variants reinterpret some ASCII bytes. JIS uses byte pairs.
pub const fn non_ascii(kind: i32) -> bool {
    matches!(kind, IBM942 | IBM943 | IBM949 | IBM33722) || jis(kind)
}
pub const EUC_LINUX: i32 = 512;
pub const EUC_JP: i32 = 513;
pub const EUC_OPEN: i32 = 514;
const EUC_OPEN_8: i32 = 515;
pub const GB18030: i32 = 516;
pub const IBM33722: i32 = 517;
pub const IBM29626C: i32 = 518;
const MISSING: u16 = 0xffff;
use super::record::Record;
pub static CODECS: LazyLock<Vec<Codec>> = LazyLock::new(|| {
    super::double_byte_records()
        .iter()
        .chain(&taiwan::RECORDS)
        .enumerate()
        .map(|(i, record)| {
            let mut fields = record.metadata.split('\t');
            let versions = fields.next().unwrap();
            let name = fields.next().unwrap();
            let kind = match name {
                "x-IBM970" if versions == "8" => IBM970_8,
                "x-IBM970" => IBM970,
                "x-IBM1383" if versions == "8" => IBM1383_8,
                "x-IBM1383" => IBM1383,
                "x-IBM942" => IBM942,
                "x-IBM943" => IBM943,
                "x-IBM949" => IBM949,
                "x-euc-jp-linux" => EUC_LINUX,
                "x-JIS0208" if versions == "8" => JIS0208_8,
                "x-JIS0208" => JIS0208,
                "JIS_X0212-1990" if versions == "8" => JIS0212_8,
                "JIS_X0212-1990" => JIS0212,
                "x-IBM33722" => IBM33722,
                "x-IBM29626C" => IBM29626C,
                "x-SJIS_0213" => jis0213::FIRST,
                "x-MS932_0213" => jis0213::LAST,
                name if name.contains("HKSCS") => hkscs::kind(name, versions),
                "x-EUC-TW" => EUC_TW,
                "x-IBM964" => IBM964,
                "GB18030" => GB18030,
                "EUC-JP" => EUC_JP,
                "x-eucJP-Open" if versions == "8" => EUC_OPEN_8,
                "x-eucJP-Open" => EUC_OPEN,
                _ => BASE + i as i32,
            };
            Codec {
                versions,
                name,
                historical: fields.next().unwrap(),
                label: fields.next().unwrap(),
                hashes: [fields.next().unwrap(), fields.next().unwrap()],
                mode: fields.next().unwrap(),
                reuse_encoder: fields.next().unwrap() == "=",
                record,
                aliases: fields.collect(),
                kind,
                decoder: OnceLock::new(),
                encoder: OnceLock::new(),
            }
        })
        .collect()
});

pub fn codec(kind: i32) -> Option<&'static Codec> {
    if kind < BASE {
        return None;
    }
    if kind >= IBM970_8 {
        return CODECS.iter().find(|c| c.kind == kind);
    }
    CODECS
        .get((kind - BASE) as usize)
        .filter(|c| c.kind == kind)
}
pub struct Codec {
    pub versions: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub historical: &'static str,
    pub aliases: Vec<&'static str>,
    pub kind: i32,
    hashes: [&'static str; 2],
    mode: &'static str,
    reuse_encoder: bool,
    record: &'static Record,
    decoder: OnceLock<Box<Table>>,
    encoder: OnceLock<Box<Table>>,
}

// GB18030 four-byte BMP pointers. Most pages have a constant delta.
// Only materialize individual entries on pages containing discontinuities.
enum Page {
    Linear(u16),
    Dense(Box<[u16; 256]>),
}
const BMP_END: usize = 39420;
fn gb_pages(ranges: &[[u16; 2]]) -> Vec<Page> {
    let mut starts = ranges.iter().map(|&[p, u]| (p as usize, u)).peekable();
    let mut delta = 0;
    (0..BMP_END)
        .step_by(256)
        .map(|base| {
            let mut page = [0; 256];
            let mut linear = true;
            for (i, val) in page.iter_mut().enumerate() {
                let p = base + i;
                if let Some((_, u)) = starts.next_if(|&(start, _)| start == p) {
                    delta = u.wrapping_sub(p as u16);
                    linear &= i == 0;
                }
                *val = delta.wrapping_add(p as u16);
            }
            if linear {
                Page::Linear(page[0])
            } else {
                Page::Dense(Box::new(page))
            }
        })
        .collect()
}
pub fn pointer_bytes(p: u32) -> [u8; 4] {
    [
        129 + (p / 12600) as u8,
        48 + ((p / 1260) % 10) as u8,
        129 + ((p / 10) % 126) as u8,
        48 + (p % 10) as u8,
    ]
}

// Row zero is the shared missing row. Only allocate populated pages.
pub struct Table {
    euc: bool,
    gb: bool,
    pages: Vec<Page>,
    index: [u16; 256],
    alternate: Option<Box<[u16; 256]>>,
    rows: Vec<[u16; 256]>,
}

impl Table {
    fn new(euc: bool, gb: bool) -> Self {
        Self {
            euc,
            gb,
            pages: Vec::new(),
            index: [0; 256],
            alternate: None,
            rows: vec![[MISSING; 256]],
        }
    }
    fn set(&mut self, key: u16, value: u16) {
        let [hi, lo] = key.to_be_bytes();
        let id = &mut self.index[hi as usize];
        if *id == 0 {
            *id = self.rows.len() as u16;
            self.rows.push([MISSING; 256]);
        }
        self.rows[*id as usize][lo as usize] = value;
    }
    fn apply(&mut self, diff: &[[u16; 3]], original: Option<&[u16; 256]>) {
        for &[first, last, value] in diff {
            for k in first..=last {
                let hi = (k >> 8) as usize;
                if let Some(base) = original
                    && self.index[hi] == base[hi]
                {
                    let page = self.rows[base[hi] as usize];
                    self.index[hi] = self.rows.len() as u16;
                    self.rows.push(page);
                }
                self.set(k, value + (k - first));
            }
        }
    }
    fn finish(mut self, diff: &[[u16; 3]]) -> Self {
        self.apply(diff, None);
        self
    }
    #[inline]
    fn bmp(&self, p: usize) -> u16 {
        match &self.pages[p >> 8] {
            Page::Linear(base) => base + (p & 255) as u16,
            Page::Dense(row) => row[p & 255],
        }
    }
}

// A JIS view only changes the wire representation. Both directions use
// the same EUC-JP pages, even when callers request different Java versions.
#[derive(Clone, Copy)]
pub struct View<'a> {
    map: &'a Table,
    index: &'a [u16; 256],
    kind: i32,
}
impl View<'_> {
    #[inline]
    pub(super) fn get(&self, key: u16) -> u16 {
        let [hi, lo] = key.to_be_bytes();
        self.map.rows[self.index[hi as usize] as usize][lo as usize]
    }
    pub(super) fn four_byte_supplementary(&self) -> bool {
        self.map.gb || self.kind == EUC_TW
    }
    pub fn replacement(&self) -> &'static [u8] {
        replacement(self.kind)
    }
    #[inline]
    pub fn encode(&self, ch: char) -> Option<u16> {
        if ch as u32 > 0xffff && self.is_0213() {
            return jis0213::supplementary(ch);
        }
        if ch as u32 >= 0xfffd && (hkscs::FIRST..=hkscs::LAST).contains(&self.kind) {
            return hkscs::encode(self.kind, ch as u32);
        }
        let code = self.get(u16::try_from(ch as u32).ok()?);
        if jis(self.kind) {
            let mask = if self.kind >= JIS0212 { 0x0080 } else { 0x8080 };
            let pair = code & 0x7f7f;
            if code & 0x8080 != mask
                || !(0x21..=0x7e).contains(&(pair >> 8))
                || !(0x21..=0x7e).contains(&(pair & 255))
            {
                return None;
            }
            return Some(pair);
        }
        (code != MISSING).then_some(code)
    }
    #[inline]
    pub fn write(&self, ch: char, out: &mut [u8; 4]) -> Option<usize> {
        if matches!(self.kind, EUC_TW | IBM964) {
            return taiwan::write(self.kind, ch, out);
        }
        if self.map.gb && ch as u32 > 0xffff {
            *out = pointer_bytes(ch as u32 - 0x10000 + 189000);
            return Some(4);
        }
        let code = self.encode(ch)?;
        if code < 256 {
            out[0] = code as u8;
            Some(1)
        } else if self.map.gb && (code < 0x8100 || code & 255 < 64) {
            // Four-byte pointers occupy unused two-byte keys (see DoubleByteCharsets.java).
            let p = if code < 0x8100 {
                code - 256
            } else {
                32768 + ((code >> 8) - 129) * 64 + (code & 63)
            };
            *out = pointer_bytes(p as u32);
            Some(4)
        } else if self.map.euc && !jis(self.kind) && code < 0x8000 {
            out[0] = 0x8f;
            out[1..3].copy_from_slice(&(code | 0x8000).to_be_bytes());
            Some(3)
        } else {
            out[..2].copy_from_slice(&code.to_be_bytes());
            Some(2)
        }
    }
    pub fn encode_text(&self, text: &str, strict: bool) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len());
        let mut buf = [0; 4];
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if let Some(base) = self.pending_base(ch)
                && let Some(next) = chars.peek().and_then(|c| u16::try_from(*c as u32).ok())
                && let Some(pair) = self.combine(base, next)
            {
                out.extend_from_slice(&pair.to_be_bytes());
                chars.next();
                continue;
            }
            if let Some(n) = self.write(ch, &mut buf) {
                match n {
                    1 => out.push(buf[0]),
                    2 => out.extend_from_slice(&buf[..2]),
                    3 => out.extend_from_slice(&buf[..3]),
                    _ => out.extend_from_slice(&buf[..n]),
                }
            } else if strict {
                return None;
            } else {
                out.extend_from_slice(self.replacement());
            }
        }
        Some(out)
    }
    pub fn decode_text(&self, input: &[u8], strict: bool) -> Option<String> {
        let mut text = String::with_capacity(input.len());
        self.visit(input, true, |unit, _, _, _| {
            if strict && unit.is_none() {
                return Err(());
            }
            text.push(
                unit.and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER),
            );
            Ok(())
        })
        .ok()?;
        Some(text)
    }

    // Return the consumed prefix. A partial pair remains with the caller.
    pub fn visit<E>(
        &self,
        input: &[u8],
        end: bool,
        emit: impl FnMut(Option<u32>, usize, usize, bool) -> Result<(), E>,
    ) -> Result<usize, E> {
        // Dispatch once per window so the two-byte loop never needs
        // supplementary or JIS state checks for individual characters.
        if matches!(self.kind, EUC_TW | IBM964) {
            return self.visit_window::<false, false, true, _>(input, end, emit);
        }
        if self.map.gb {
            self.visit_window::<true, false, false, _>(input, end, emit)
        } else if jis(self.kind) {
            self.visit_window::<false, true, false, _>(input, end, emit)
        } else {
            self.visit_window::<false, false, false, _>(input, end, emit)
        }
    }
    fn visit_window<const GB: bool, const JIS: bool, const TW: bool, E>(
        &self,
        input: &[u8],
        end: bool,
        mut emit: impl FnMut(Option<u32>, usize, usize, bool) -> Result<(), E>,
    ) -> Result<usize, E> {
        let mut i = 0;
        if GB {
            for b in input.chunks_exact(4) {
                if !(144..=227).contains(&b[0])
                    || !b[1].is_ascii_digit()
                    || !(129..=254).contains(&b[2])
                    || !b[3].is_ascii_digit()
                {
                    break;
                }
                let p = (b[0] - 144) as u32 * 12600
                    + (b[1] - 48) as u32 * 1260
                    + (b[2] - 129) as u32 * 10
                    + (b[3] - 48) as u32;
                if p >= 0x100000 {
                    break;
                }
                emit(Some(p + 0x10000), i, 4, false)?;
                i += 4;
            }
        }
        if JIS {
            let mask = if self.kind >= JIS0212 { 0x0080 } else { 0x8080 };
            for pair in input.chunks_exact(2) {
                if !pair.iter().all(|b| (0x21..=0x7e).contains(b)) {
                    break;
                }
                let u = self.get(u16::from_be_bytes([pair[0], pair[1]]) | mask);
                if u == MISSING {
                    break;
                }
                emit(Some(u.into()), i, 2, false)?;
                i += 2;
            }
        }
        if !GB && !JIS && !TW {
            // Try a mapped pair first. High-byte pair keys exclude valid
            // singles. Lower keys also store singles and EUC-JP triples.
            while let [first, second, ..] = &input[i..] {
                if *first >= 128 {
                    let pair = self.get(u16::from_be_bytes([*first, *second]));
                    if pair != MISSING && !(0xd800..=0xdfff).contains(&pair) {
                        emit(Some(pair.into()), i, 2, false)?;
                        i += 2;
                        continue;
                    }
                }
                let single = self.get(*first as u16);
                if single == MISSING {
                    break;
                }
                emit(Some(single.into()), i, 1, false)?;
                i += 1;
            }
        }
        while i < input.len() {
            let (unit, width, unmappable) = match if TW {
                taiwan::next(self.kind, &input[i..])
            } else {
                self.next_unit::<GB, JIS>(&input[i..])
            } {
                Decoded::Unit(u, n) => (Some(u.into()), n, false),
                Decoded::Composite([a, b]) => {
                    emit(Some(a.into()), i, 0, false)?;
                    (Some(b.into()), 2, false)
                }
                Decoded::Supplementary(cp) => (Some(cp), if GB || TW { 4 } else { 2 }, false),
                Decoded::Incomplete if !end => break,
                Decoded::Incomplete => (None, input.len() - i, false),
                Decoded::Malformed(n) => (None, n, false),
                Decoded::Reserved => (None, 4, false),
                Decoded::Unmappable(n) => (None, n, true),
            };
            emit(unit, i, width, unmappable)?;
            i += width;
        }
        Ok(i)
    }
    #[inline]
    pub fn next(&self, input: &[u8]) -> Decoded {
        if matches!(self.kind, EUC_TW | IBM964) {
            return taiwan::next(self.kind, input);
        }
        if self.map.gb {
            self.next_unit::<true, false>(input)
        } else if jis(self.kind) {
            self.next_unit::<false, true>(input)
        } else {
            self.next_unit::<false, false>(input)
        }
    }
    #[inline(always)]
    fn next_unit<const GB: bool, const JIS: bool>(&self, input: &[u8]) -> Decoded {
        let b = input[0];
        if JIS {
            let Some(&second) = input.get(1) else {
                return Decoded::Incomplete;
            };
            let high = if self.kind >= JIS0212 { 0 } else { 0x80 };
            let valid = |v: u8| (0x21..=0x7e).contains(&v);
            if valid(b) && valid(second) {
                let unit = self.get(u16::from_be_bytes([b | high, second | 0x80]));
                if unit != MISSING {
                    return Decoded::Unit(unit, 2);
                }
            }
            if matches!(self.kind, JIS0208_8 | JIS0212_8) {
                let lead = |v: u8| valid(v) && self.index[(v | high) as usize] != 0;
                if !lead(b) || lead(second) {
                    return Decoded::Malformed(1);
                }
            }
            return Decoded::Unmappable(2);
        }
        let single = self.get(b as u16);
        if single != MISSING {
            return Decoded::Unit(single, 1);
        }
        if GB && !(129..=254).contains(&b) {
            return Decoded::Malformed(1);
        }
        if self.kind == IBM33722 {
            if matches!(b, 0xa0 | 0xff) {
                return Decoded::Malformed(1);
            }
            let width = if b == 0x8f { 3 } else { 2 };
            if input.len() < width {
                return Decoded::Incomplete;
            }
            for i in 1..width {
                if !(0xa1..=0xfe).contains(&input[i]) {
                    return Decoded::Malformed(i + 1);
                }
            }
        }
        // Simple EUC rejects shift bytes even at the end of a partial buffer.
        let simple_euc = (IBM970_8..=IBM1383).contains(&self.kind);
        if matches!(b, 0x8e | 0x8f) && simple_euc {
            return Decoded::Malformed(1);
        }
        let Some(&b2) = input.get(1) else {
            return Decoded::Incomplete;
        };
        if GB {
            match b2 {
                0..=47 => return Decoded::Malformed(1),
                48..=57 => {
                    let [_, _, third, last, ..] = *input else {
                        return Decoded::Incomplete;
                    };
                    if !(129..=254).contains(&third) {
                        return Decoded::Malformed(3);
                    }
                    if !last.is_ascii_digit() {
                        return Decoded::Malformed(4);
                    }
                    let p = (b - 129) as usize * 12600
                        + (b2 - 48) as usize * 1260
                        + (third - 129) as usize * 10
                        + (last - 48) as usize;
                    return if p < BMP_END {
                        Decoded::Unit(self.map.bmp(p), 4)
                    } else if (189000..1237576).contains(&p) {
                        Decoded::Supplementary(p as u32 - 189000 + 0x10000)
                    } else {
                        Decoded::Reserved
                    };
                }
                58..=63 | 127 | 255 => return Decoded::Malformed(2),
                _ => {}
            }
        }
        if self.map.euc && b == 0x8f {
            let Some(&third) = input.get(2) else {
                return Decoded::Incomplete;
            };
            // The unused high-byte range 01..7f holds the JIS X 0212 plane.
            let u = if b2 > 0x80 {
                let plane = if self.kind == EUC_JP {
                    jis0212_table()
                } else {
                    self.map
                };
                plane.rows[plane.index[(b2 - 0x80) as usize] as usize][third as usize]
            } else {
                MISSING
            };
            return if u == MISSING {
                Decoded::Unmappable(3)
            } else {
                Decoded::Unit(u, 3)
            };
        }
        let unit = self.get(u16::from_be_bytes([b, b2]));
        if (jis0213::MARKER..=0xdfff).contains(&unit) {
            jis0213::decode(unit)
        } else if unit == hkscs::MARKER {
            Decoded::Supplementary(
                0x20000 + u32::from(hkscs::low(u16::from_be_bytes([b, b2])).unwrap()),
            )
        } else if unit != MISSING {
            Decoded::Unit(unit, 2)
        } else if self.is_0213() {
            Decoded::Unmappable(if self.get(b2.into()) == MISSING { 2 } else { 1 })
        } else if self.map.euc || simple_euc || (hkscs::FIRST..=hkscs::LAST).contains(&self.kind) {
            Decoded::Unmappable(2)
        } else if self.index[b as usize] == 0
            || self.index[b2 as usize] != 0
            || self.get(b2 as u16) != MISSING
        {
            Decoded::Malformed(1)
        } else {
            Decoded::Unmappable(2)
        }
    }
}

pub fn replacement(kind: i32) -> &'static [u8] {
    match kind {
        JIS0208 | JIS0208_8 => &[0x21, 0x29],
        JIS0212 | JIS0212_8 => &[0x22, 0x44],
        _ => b"?",
    }
}

pub enum Decoded {
    Unit(u16, usize),
    Incomplete,
    Malformed(usize),
    Reserved,
    Supplementary(u32),
    Composite([u16; 2]),
    Unmappable(usize),
}

// EUC-JP uses this plane only after the 0x8f prefix. Both Java release
// variants of JIS X 0212 access the same rows without loading JIS X 0208.
static JIS0212_MAP: OnceLock<Box<Table>> = OnceLock::new();

fn jis0212_table() -> &'static Table {
    JIS0212_MAP.get_or_init(|| {
        let source = codec(JIS0212).unwrap();
        source.with_alternate(source.build_decoder(false), false)
    })
}

impl Codec {
    fn template(&self) -> &Self {
        if !self.mode.is_empty() {
            return self;
        }
        CODECS
            .iter()
            .find(|c| c.name == self.name && !c.mode.is_empty())
            .unwrap()
    }
    // Related variants copy only the pages touched by their patches.
    // Choose the page index once per view, with no patch lookup per scalar.
    fn with_alternate(&self, mut table: Table, encode: bool) -> Box<Table> {
        if let Some(alt) = CODECS
            .iter()
            .find(|c| c.mode == "VIEW" && c.label == self.name)
        {
            let mut alternate = Box::new(table.index);
            table.apply(
                if encode {
                    alt.record.encode
                } else {
                    alt.record.decode
                },
                Some(&alternate),
            );
            std::mem::swap(&mut table.index, &mut *alternate);
            table.alternate = Some(alternate);
        }
        table.rows.shrink_to_fit();
        Box::new(table)
    }
    fn view(&self, encode: bool) -> View<'_> {
        let owner = if jis(self.kind) {
            codec(EUC_JP).unwrap()
        } else if self.mode == "VIEW" {
            CODECS.iter().find(|c| c.name == self.label).unwrap()
        } else {
            self
        };
        let map = if matches!(self.kind, EUC_TW | IBM964) {
            static EMPTY: LazyLock<Table> = LazyLock::new(|| Table::new(false, false));
            &*EMPTY
        } else if encode {
            owner.encoder_table()
        } else if matches!(self.kind, JIS0212 | JIS0212_8) {
            jis0212_table()
        } else {
            owner.decoder_table()
        };
        let index = if self.mode == "VIEW" {
            map.alternate.as_deref().unwrap()
        } else {
            &map.index
        };
        View {
            map,
            index,
            kind: self.kind,
        }
    }
    pub fn decoder(&self) -> View<'_> {
        self.view(false)
    }
    fn decoder_table(&self) -> &Table {
        let template = self.template();
        if self.mode.is_empty() && self.record.decode.is_empty() {
            return template.decoder_table();
        }
        self.decoder
            .get_or_init(|| self.with_alternate(self.build_decoder(false), false))
    }
    // OpenJDK MS932_0213 selects the Windows mapping first for byte
    // pairs and BMP encoding, with SJIS_0213 filling the gaps.
    fn merge_ms932(&self, encode: bool) -> Table {
        let win = CODECS.iter().find(|c| c.name == "windows-31j").unwrap();
        let sjis = codec(jis0213::FIRST).unwrap();
        // Reuse already loaded tables. Keep a temporary table only while
        // filling its part of the result if that codec is otherwise unused.
        let mut result = Table::new(false, false);
        for src in [sjis, win] {
            let scratch;
            let map = if encode {
                src.encoder.get().map(Box::as_ref)
            } else {
                src.decoder.get().map(Box::as_ref)
            };
            let source = match map {
                Some(map) => map,
                None => {
                    scratch = if encode {
                        src.build_encoder()
                    } else {
                        Box::new(src.build_decoder(false))
                    };
                    &*scratch
                }
            };
            for (hi, &row) in source.index.iter().enumerate() {
                if row == 0 || (hi == 0 && !encode && src.name == "windows-31j") {
                    continue;
                }
                for (lo, &u) in source.rows[row as usize].iter().enumerate() {
                    if u != MISSING {
                        result.set((hi * 256 + lo) as u16, u);
                    }
                }
            }
        }
        result.rows.shrink_to_fit();
        result
    }
    fn build_decoder(&self, both_planes: bool) -> Table {
        if self.kind == jis0213::LAST {
            return self.merge_ms932(false);
        }
        let template = if self.kind == JIS0212 {
            codec(EUC_JP).unwrap()
        } else {
            self.template()
        };
        let mut table = Table::new(
            matches!(self.kind, JIS0212 | IBM33722 | IBM29626C)
                || (EUC_LINUX..GB18030).contains(&self.kind),
            self.kind == GB18030,
        );
        let base = crate::Encoding::for_label_base(self.label.as_bytes()).unwrap();
        let johab = self.name == "x-Johab";
        if johab {
            for i in 0..11172 {
                table.set(johab::syllable(i), 0xac00 + i);
            }
        }
        let ibm948 = self.name == "x-IBM948";
        let mut bytes = [0u8; 768];
        let mut units = [0u16; 256];
        let explicit = template
            .record
            .runs
            .iter()
            .map(|&[lo, hi]| (lo as usize, hi as usize));
        // GB18030 covers the entire two-byte grammar, including the one
        // mapping corrected below. Avoid storing 253 separate intervals.
        let full = (template.mode == "*")
            .then_some(())
            .into_iter()
            .flat_map(|_| {
                std::iter::once((0, 127)).chain((129..=254).flat_map(|hi| {
                    let base = hi * 256;
                    [(base + 64, base + 126), (base + 128, base + 254)]
                }))
            });
        for (mut first, end) in explicit.chain(full) {
            if !both_planes
                && matches!(self.kind, EUC_JP | JIS0212)
                && ((256..0x8000).contains(&first) != (self.kind == JIS0212))
            {
                continue;
            }
            while first <= end {
                if (hkscs::FIRST..=hkscs::LAST).contains(&self.kind)
                    && hkscs::low(first as u16).is_some()
                {
                    table.set(first as u16, hkscs::MARKER);
                    first += 1;
                    continue;
                }
                let n = (end - first + 1).min(256 - first % 256);
                let n = if (hkscs::FIRST..=hkscs::LAST).contains(&self.kind) {
                    (1..n)
                        .find(|i| hkscs::low((first + i) as u16).is_some())
                        .unwrap_or(n)
                } else {
                    n
                };
                let width = if first < 256 {
                    1
                } else if table.euc && first < 0x8000 {
                    3
                } else {
                    2
                };
                for i in 0..n {
                    let code = (first + i) as u16;
                    if width == 1 {
                        bytes[i] = code as u8;
                    } else if width == 3 {
                        bytes[3 * i] = 0x8f;
                        bytes[3 * i + 1..3 * i + 3].copy_from_slice(&(code | 0x8000).to_be_bytes());
                    } else {
                        let source = if ibm948 {
                            ibm948::big5_position(code)
                        } else if johab {
                            johab::euc_kr_position(code)
                        } else {
                            code
                        };
                        bytes[i * 2..i * 2 + 2].copy_from_slice(&source.to_be_bytes());
                    }
                }
                let (r, read, written) = base.base_decoder().decode_to_utf16_without_replacement(
                    &bytes[..n * width],
                    &mut units,
                    true,
                );
                assert!(
                    matches!(r, crate::DecoderResult::InputEmpty)
                        && read == n * width
                        && written == n
                );
                for (i, &u) in units[..n].iter().enumerate() {
                    table.set((first + i) as u16, u);
                }
                first += n;
            }
        }
        if self.mode.is_empty() {
            table = table.finish(template.record.decode);
        }
        if !self.record.gb.is_empty() {
            table.pages = gb_pages(self.record.gb);
        }
        table.finish(self.record.decode)
    }
    pub fn encoder(&self) -> View<'_> {
        self.view(true)
    }
    fn encoder_table(&self) -> &Table {
        if self.reuse_encoder
            && ((hkscs::FIRST..=hkscs::LAST).contains(&self.kind)
                || self.hashes[1] == self.template().hashes[1])
        {
            return self.template().encoder_table();
        }
        self.encoder.get_or_init(|| self.build_encoder())
    }
    fn build_encoder(&self) -> Box<Table> {
        if self.kind == jis0213::LAST {
            return Box::new(self.merge_ms932(true));
        }
        // Deriving the inverse must not pin an unused decoder. Reuse an
        // existing forward map, including an identical release variant.
        let owner = if self.mode.is_empty() && self.record.decode.is_empty() {
            self.template()
        } else {
            self
        };
        // Only an encode-first call needs both planes in one temporary map.
        // If either decoder is live, reuse it and build only the missing one.
        let cached = owner.decoder.get();
        let both_planes = self.kind == EUC_JP && cached.is_none() && JIS0212_MAP.get().is_none();
        let temporary;
        let decoder: &Table = if let Some(table) = cached {
            table
        } else {
            temporary = owner.build_decoder(both_planes);
            &temporary
        };
        let mut table = Table::new(decoder.euc, decoder.gb);
        let extra;
        let plane = if self.kind == EUC_JP && !both_planes {
            let source = codec(JIS0212).unwrap();
            Some(if let Some(map) = JIS0212_MAP.get() {
                map.as_ref()
            } else {
                extra = source.build_decoder(false);
                &extra
            })
        } else {
            None
        };
        for hi in 0..256 {
            let decoder = if (1..128).contains(&hi) {
                plane.unwrap_or(decoder)
            } else {
                decoder
            };
            let row = decoder.index[hi];
            if row == 0 {
                continue;
            }
            for (lo, &u) in decoder.rows[row as usize].iter().enumerate() {
                if u != MISSING && !(0xd800..=0xdfff).contains(&u) {
                    table.set(u, (hi * 256 + lo) as u16);
                }
            }
        }
        if decoder.gb {
            for p in 0..BMP_END {
                let code = if p < 32768 {
                    256 + p
                } else {
                    0x8100 + ((p - 32768) / 64) * 256 + p % 64
                };
                table.set(decoder.bmp(p), code as u16);
            }
        }
        self.with_alternate(
            table.finish(if self.reuse_encoder {
                self.template().record.encode
            } else {
                self.record.encode
            }),
            true,
        )
    }

    // Used by build.rs to reject changes to the underlying dependency tables.
    pub fn verify(&self) {
        if matches!(self.kind, EUC_TW | IBM964) {
            return taiwan::verify(self.kind);
        }
        for (direction, (table, hash)) in [self.decoder(), self.encoder()]
            .into_iter()
            .zip(self.hashes)
            .enumerate()
        {
            let mut actual = (0..=u16::MAX).fold(0u64, |d, k| {
                let value = if self.kind == EUC_JP && direction == 0 && (256..0x8000).contains(&k) {
                    let [lead, trail] = k.to_be_bytes();
                    match table.next(&[0x8f, lead | 0x80, trail]) {
                        Decoded::Unit(u, 3) => u,
                        _ => MISSING,
                    }
                } else if direction == 1
                    && k == 0xfffd
                    && (hkscs::FIRST..=hkscs::LAST).contains(&self.kind)
                {
                    table.encode(char::REPLACEMENT_CHARACTER).unwrap_or(MISSING)
                } else if !jis(self.kind) {
                    table.get(k)
                } else if direction == 0 {
                    match table.next(&k.to_be_bytes()) {
                        Decoded::Unit(u, 2) => u,
                        _ => MISSING,
                    }
                } else {
                    char::from_u32(k.into())
                        .and_then(|ch| table.encode(ch))
                        .unwrap_or(MISSING)
                };
                d.wrapping_mul(16777619).wrapping_add(value as u64)
            });
            if (hkscs::FIRST..=hkscs::LAST).contains(&self.kind) {
                for key in 0..=u16::MAX {
                    let value = if direction == 0 {
                        (table.get(key) == hkscs::MARKER).then(|| hkscs::low(key).unwrap())
                    } else {
                        table.encode(char::from_u32(0x20000 + key as u32).unwrap())
                    };
                    actual = actual
                        .wrapping_mul(16777619)
                        .wrapping_add(value.unwrap_or(MISSING) as u64);
                }
            }
            if direction == 1 && table.is_0213() {
                for key in 0..=u16::MAX {
                    let value = table.encode(char::from_u32(0x20000 + key as u32).unwrap());
                    actual = actual
                        .wrapping_mul(16777619)
                        .wrapping_add(value.unwrap_or(MISSING) as u64);
                }
            }
            if !table.map.pages.is_empty() {
                for p in 0..BMP_END {
                    actual = actual
                        .wrapping_mul(16777619)
                        .wrapping_add(table.map.bmp(p) as u64);
                }
            }
            assert_eq!(
                actual,
                u64::from_str_radix(hash, 16).unwrap(),
                "Regenerate {} mappings",
                self.name
            );
        }
    }
}

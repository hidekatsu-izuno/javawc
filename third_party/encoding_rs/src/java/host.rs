//! OpenJDK host EBCDIC charsets. SO/SI state belongs to each stream.
//! Only modified 256-unit pages are copied when a codec extends another.
use super::double_byte;
pub enum HostUnit {
    Shift,
    Unit(u16, usize),
    Malformed(usize),
    Unmappable(usize),
    Incomplete,
}
use std::sync::{Arc, LazyLock, OnceLock};

// Java 8's DBCS-only decoders resynchronize differently on bad pairs.
pub const FIRST: i32 = 218;
pub const IBM300: i32 = 220;
pub const IBM834: i32 = 221;
pub const LAST: i32 = 227;
pub const MIXED: i32 = 222;
pub const SO: u8 = 14;
pub const SI: u8 = 15;
const NONE: u16 = 0xffff;

#[derive(Clone)]
struct Pages([Option<Arc<[u16; 256]>>; 256]);
impl Pages {
    fn empty() -> Self {
        Self([const { None }; 256])
    }
    fn get(&self, key: u16) -> u16 {
        self.0[(key >> 8) as usize]
            .as_ref()
            .map_or(NONE, |row| row[(key & 255) as usize])
    }
    fn set(&mut self, key: u16, value: u16) {
        let page = self.0[(key >> 8) as usize].get_or_insert_with(|| Arc::new([NONE; 256]));
        Arc::make_mut(page)[(key & 255) as usize] = value;
    }
    fn hash(&self) -> u64 {
        (0..=65535u16).fold(0u64, |h, k| {
            h.wrapping_mul(16777619).wrapping_add(self.get(k) as u64)
        })
    }
}
pub struct Codec {
    pub name: &'static str,
    pub historical: &'static str,
    pub aliases: Vec<&'static str>,
    pub kind: i32,
    parent: &'static str,
    base: &'static str,
    data: &'static [u8],
    reverse: &'static [u8],
    hashes: [u64; 2],
    decoder: OnceLock<Box<Pages>>,
    encoder: OnceLock<Box<Pages>>,
}

pub static CODECS: LazyLock<Vec<Codec>> = LazyLock::new(|| {
    let bytes = include_bytes!("../../data/host.bin");
    include_str!("../../data/host.tsv")
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let f: Vec<_> = line.split('\t').collect();
            let start: usize = f[4].parse().unwrap();
            let end = start + f[5].parse::<usize>().unwrap();
            Codec {
                name: f[0],
                historical: f[1],
                parent: f[2],
                base: f[3],
                kind: IBM300 + i as i32,
                data: &bytes[start..end],
                reverse: &bytes[end..end + f[6].parse::<usize>().unwrap()],
                hashes: [f[7].parse().unwrap(), f[8].parse().unwrap()],
                aliases: f[9..].to_vec(),
                decoder: OnceLock::new(),
                encoder: OnceLock::new(),
            }
        })
        .collect()
});

pub fn codec(kind: i32) -> Option<&'static Codec> {
    if !(FIRST..=LAST).contains(&kind) {
        return None;
    }
    CODECS.get((kind - if kind < IBM300 { FIRST } else { IBM300 }) as usize)
}

pub fn replacement(kind: i32) -> &'static [u8] {
    match kind {
        FIRST | IBM300 => &[0x42, 0x6f],
        219 | IBM834 => &[0xfe, 0xfe],
        _ => &[0x6f],
    }
}
impl Codec {
    fn forward(&self) -> &Pages {
        self.decoder.get_or_init(|| {
            let mut table = if self.parent.is_empty() {
                Pages::empty()
            } else {
                CODECS
                    .iter()
                    .find(|c| c.name == self.parent)
                    .unwrap()
                    .forward()
                    .clone()
            };
            table.0[0] = None;
            let base = double_byte::CODECS
                .iter()
                .find(|c| c.name == self.base)
                .map(|c| c.decoder());
            let mut words = self
                .data
                .chunks_exact(2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]));
            while let Some(first) = words.next() {
                let header = words.next().unwrap();
                let source = if header >> 14 == 0 {
                    0
                } else {
                    words.next().unwrap()
                };
                for i in 0..header & 0x3fff {
                    let v = match header >> 14 {
                        0 => words.next().unwrap(),
                        1 => source + i,
                        2 => base.unwrap().get(source + i),
                        _ => unreachable!(),
                    };
                    table.set(first + i, v)
                }
            }
            Box::new(table)
        })
    }
    fn inverse(&self) -> &Pages {
        self.encoder.get_or_init(|| {
            let mut table = Pages::empty();
            for (hi, page) in self.forward().0.iter().enumerate() {
                let Some(page) = page else { continue };
                for (lo, &ch) in page.iter().enumerate() {
                    if ch != NONE {
                        table.set(ch, (hi * 256 + lo) as u16);
                    }
                }
            }
            for p in self.reverse.chunks_exact(4) {
                table.set(
                    u16::from_le_bytes([p[0], p[1]]),
                    u16::from_le_bytes([p[2], p[3]]),
                );
            }
            Box::new(table)
        })
    }
    pub fn verify(&self) {
        assert_eq!(
            self.hashes,
            [self.forward().hash(), self.inverse().hash()],
            "{}",
            self.name
        );
    }
    pub fn encode(&self, ch: char) -> Option<u16> {
        let code = self.inverse().get(u16::try_from(ch as u32).ok()?);
        (code != NONE).then_some(code)
    }
    pub fn next(&self, src: &[u8], shifted: &mut bool, legacy: bool) -> HostUnit {
        let Some(&lead) = src.first() else {
            return HostUnit::Incomplete;
        };
        if self.kind >= MIXED {
            if matches!(lead, SO | SI) {
                if *shifted == (lead == SO) {
                    return HostUnit::Malformed(1);
                }
                *shifted = lead == SO;
                return HostUnit::Shift;
            }
            if !*shifted {
                return match self.forward().get(lead.into()) {
                    NONE => HostUnit::Unmappable(1),
                    u => HostUnit::Unit(u, 1),
                };
            }
        }
        let Some(&trail) = src.get(1) else {
            return HostUnit::Incomplete;
        };
        let key = u16::from_be_bytes([lead, trail]);
        let table = self.forward();
        let value = if lead == 0 { NONE } else { table.get(key) };
        if value != NONE {
            return HostUnit::Unit(value, 2);
        }
        if self.kind >= MIXED {
            if key != 0x4040 && (![lead, trail].iter().all(|b| (0x41..=0xfe).contains(b))) {
                return HostUnit::Malformed(2);
            }
        } else if legacy && (table.0[lead as usize].is_none() || table.0[trail as usize].is_some())
        {
            return HostUnit::Malformed(1);
        }
        HostUnit::Unmappable(2)
    }
}

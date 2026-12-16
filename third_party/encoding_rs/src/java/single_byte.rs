//! Release-specific OpenJDK single-byte codecs. Only materialize a conversion
//! table when the codec is actually used, not when enumerating charset names.
#[path = "single_byte_base.rs"]
mod base;
use std::sync::{LazyLock, OnceLock};

pub const BASE: i32 = 10;
pub struct Codec {
    pub name: &'static str,
    pub historical: &'static str,
    pub kind: i32,
    pub versions: &'static str,
    pub aliases: Vec<&'static str>,
    data: &'static str,
    mapping: OnceLock<Box<Mapping>>,
}

pub struct Mapping {
    pub ascii: bool,
    forward: [u16; 256],
    reverse: Reverse,
}

impl Mapping {
    pub fn decode(&self, byte: u8) -> Option<u16> {
        let unit = self.forward[byte as usize];
        (unit != 0xffff).then_some(unit)
    }
    pub fn encode(&self, ch: char) -> Option<u8> {
        let unit = u16::try_from(ch as u32).ok()?;
        if self.ascii && ch.is_ascii() {
            return Some(unit as u8);
        }
        self.reverse.get(unit)
    }
}

// Allocate only occupied 16-code-point blocks. Block 0 is shared by all
// absent entries. The build checks that only U+0000 maps to byte 0.
struct Reverse {
    pages: [u8; 256],
    blocks: Vec<[u8; 16]>,
}

impl Reverse {
    fn new() -> Self {
        Self {
            pages: [0; 256],
            blocks: vec![[0; 16]],
        }
    }
    fn get(&self, unit: u16) -> Option<u8> {
        let [hi, lo] = unit.to_be_bytes();
        let page = self.pages[hi as usize];
        let block = self.blocks[page as usize][(lo >> 4) as usize];
        let byte = self.blocks[block as usize][(lo & 15) as usize];
        (byte != 0 || unit == 0).then_some(byte)
    }
    fn set(&mut self, unit: u16, value: u8) {
        let [hi, lo] = unit.to_be_bytes();
        let page = &mut self.pages[hi as usize];
        if *page == 0 {
            *page = self.blocks.len().try_into().unwrap();
            self.blocks.push([0; 16]);
        }
        let mut block = self.blocks[*page as usize][(lo >> 4) as usize];
        if block == 0 {
            block = self.blocks.len().try_into().unwrap();
            self.blocks[*page as usize][(lo >> 4) as usize] = block;
            self.blocks.push([0; 16]);
        }
        self.blocks[block as usize][(lo & 15) as usize] = value;
    }
}

impl Codec {
    pub fn mapping(&self) -> &Mapping {
        self.mapping.get_or_init(|| {
            let mut fields = self.data.splitn(3, ':');
            let offset: usize = fields.next().unwrap().parse().unwrap();
            let len: usize = fields.next().unwrap().parse().unwrap();
            let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/single-byte.bin"));
            let bytes = &bytes[offset..offset + len];
            let forward = if let Some(mut table) = base::baseline(self.name) {
                for patch in bytes.chunks_exact(3) {
                    table[patch[0] as usize] = u16::from_le_bytes([patch[1], patch[2]]);
                }
                table
            } else {
                let pool = include_bytes!(concat!(env!("OUT_DIR"), "/single-byte-blocks.bin"));
                let mut forward = [0; 256];
                for (page, raw) in forward.chunks_exact_mut(8).zip(bytes.chunks_exact(2)) {
                    let offset = usize::from(u16::from_le_bytes([raw[0], raw[1]])) * 16;
                    for (unit, word) in page.iter_mut().zip(pool[offset..].chunks_exact(2)) {
                        *unit = u16::from_le_bytes([word[0], word[1]]);
                    }
                }
                forward
            };
            let mut reverse = Reverse::new();
            for (i, &unit) in forward.iter().enumerate() {
                if unit != 0xffff {
                    reverse.set(unit, i as u8);
                }
            }
            for entry in fields.next().unwrap().split_ascii_whitespace() {
                let (ch, byte) = entry.split_once(':').unwrap();
                let u = u16::from_str_radix(ch, 16).unwrap();
                if byte == "-1" {
                    reverse.set(u, 0);
                } else {
                    reverse.set(u, byte.parse().unwrap());
                }
            }
            let ascii = (0..128u8)
                .all(|b| forward[b as usize] == b as u16 && reverse.get(b as u16) == Some(b));
            reverse.blocks.shrink_to_fit();
            Box::new(Mapping {
                ascii,
                forward,
                reverse,
            })
        })
    }
}

pub static CODECS: LazyLock<Vec<Codec>> = LazyLock::new(|| {
    include_str!(concat!(env!("OUT_DIR"), "/single-byte.tsv"))
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let mut parts = line.split('\t');
            Codec {
                versions: parts.next().unwrap(),
                name: parts.next().unwrap(),
                historical: parts.next().unwrap(),
                data: parts.next().unwrap(),
                aliases: parts.collect(),
                kind: BASE + i as i32,
                mapping: OnceLock::new(),
            }
        })
        .collect()
});

pub fn codec(kind: i32) -> Option<&'static Codec> {
    if kind == super::charset_decoder::WINDOWS_1252 {
        static WINDOWS: OnceLock<&Codec> = OnceLock::new();
        return Some(
            *WINDOWS.get_or_init(|| CODECS.iter().find(|c| c.name == "windows-1252").unwrap()),
        );
    }
    if kind < BASE {
        return None;
    }
    CODECS.get((kind - BASE) as usize)
}

//! Shared incremental decoder for java.util.Properties and archive launch settings.
pub mod index;
mod platform;

use crate::wasm::archive_runtime::filesystem::temporary;

pub type Entry = (Vec<u16>, Vec<u16>);
const BACKSLASH: u16 = 92;

// These defaults are available both before linking a PropertiesLauncher
// deployment and when the application reads System.getProperties().
pub const PLATFORM_LINE_SEPARATOR: &str = if cfg!(windows) { "\r\n" } else { "\n" };
// A virtual account keeps system properties and network authentication
// independent of the account running the host process.
pub const GUEST_USER: &str = "javawc";
// A guest path only. Keep it out of explicit startup overrides so Preferences
// still distinguishes the profile default from a user-supplied java.home.
pub const GUEST_JAVA_HOME: &str = "/home/javawc/.config/javawc";
pub const PROFILE_KEYS: &[&str] = &[
    "user.name",
    "java.home",
    "java.version",
    "java.specification.version",
    "java.specification.name",
    "java.specification.vendor",
    "java.library.path",
    "os.name",
    "os.arch",
    "os.version",
    "sun.arch.data.model",
    temporary::PROPERTY,
    "java.vm.specification.version",
    "java.vm.specification.name",
    "java.vm.specification.vendor",
    "java.class.version",
    "java.vm.name",
    "java.vm.vendor",
    "java.vm.version",
    "file.encoding",
    "native.encoding",
    "sun.jnu.encoding",
    "stdout.encoding",
    "stderr.encoding",
    "file.separator",
    "path.separator",
    "line.separator",
];

pub fn profile_value(name: &str, release: i32) -> Option<String> {
    Some(match name {
        "user.name" => GUEST_USER.into(),
        "java.home" => GUEST_JAVA_HOME.into(),
        "java.version" | "java.specification.version" | "java.vm.specification.version" if release == 8 => {
            "1.8".into()
        }
        "java.version" | "java.specification.version" | "java.vm.specification.version" => release.to_string(),
        "java.class.version" => format!("{}.0", release + 44),
        "java.vm.name" => "JavaWC".into(),
        "java.vm.vendor" => "JavaWC".into(),
        "java.vm.version" => env!("CARGO_PKG_VERSION").into(),
        "java.vm.specification.name" => "Java Virtual Machine Specification".into(),
        "java.specification.name" => "Java Platform API Specification".into(),
        "java.specification.vendor" | "java.vm.specification.vendor" => "Oracle Corporation".into(),
        "java.library.path" => String::new(),
        "os.name" => platform::system_name(),
        "os.arch" => platform::architecture().into(),
        "os.version" => platform::system_version(),
        "sun.arch.data.model" => usize::BITS.to_string(),
        temporary::PROPERTY => temporary::DEFAULT.into(),
        "file.encoding" | "sun.jnu.encoding" => "UTF-8".into(),
        "native.encoding" if release >= 17 => "UTF-8".into(),
        "stdout.encoding" | "stderr.encoding" if release >= 19 => "UTF-8".into(),
        "file.separator" => "/".into(),
        "path.separator" => ":".into(),
        "line.separator" => PLATFORM_LINE_SEPARATOR.into(),
        _ => return None,
    })
}

/// The guest filesystem and process pipes use UTF-8. Apply launcher rules
/// only to startup options, leaving subsequent System.setProperty calls alone.
pub fn normalize_encodings(options: &mut std::collections::HashMap<String, String>, release: i32) {
    if release >= 9 {
        options.remove("sun.jnu.encoding");
    }
    if release >= 17 {
        options.remove("native.encoding");
    }
    if release >= 18 && options.get("file.encoding").is_some_and(|s| s == "COMPAT") {
        options.remove("file.encoding");
    }
}

pub struct Lines {
    line: Vec<u16>,
    start: bool,
    continued: bool,
    comment: bool,
    skip_lf: bool,
    boundary: Option<u16>,
    modern: bool,
}

impl Lines {
    pub fn new(modern: bool) -> Self {
        Self {
            line: Vec::new(),
            start: true,
            continued: false,
            comment: false,
            skip_lf: false,
            boundary: None,
            modern,
        }
    }

    pub fn feed(&mut self, input: &[u16], eof: bool) -> (Vec<Entry>, bool) {
        let mut entries = Vec::new();
        if let Some(ending) = self.boundary.take()
            && !self.end_line(ending, eof, &mut entries)
        {
            return (entries, true);
        }
        let mut input = input.iter().copied().peekable();
        while let Some(unit) = input.next() {
            if std::mem::take(&mut self.skip_lf) && unit == 10 {
                continue;
            }
            let newline = matches!(unit, 10 | 13);
            if self.comment {
                if newline {
                    self.comment = false;
                    self.start = true;
                    self.continued = false;
                }
                continue;
            }
            if self.start {
                if space(unit) || (newline && !self.continued) {
                    continue;
                }
                if self.line.is_empty()
                    && (self.modern || !self.continued)
                    && matches!(unit, 35 | 33)
                {
                    self.comment = true;
                    continue;
                }
                self.start = false;
                self.continued = false;
            }
            if !newline {
                self.line.push(unit);
            } else if self.line.is_empty() {
                self.start = true;
            } else if input.peek().is_none() && !eof {
                // LineReader refills at this boundary before returning the line.
                self.boundary = Some(unit);
            } else if !self.end_line(unit, eof && input.peek().is_none(), &mut entries) {
                return (entries, true);
            }
        }
        let malformed = eof && !self.line.is_empty() && !self.end_line(10, true, &mut entries);
        (entries, malformed)
    }

    fn end_line(&mut self, ending: u16, eof: bool, entries: &mut Vec<Entry>) -> bool {
        let continued = self
            .line
            .iter()
            .rev()
            .take_while(|&&unit| unit == BACKSLASH)
            .count()
            % 2
            != 0;
        if continued {
            self.line.pop();
        }
        self.start = true;
        self.skip_lf = ending == 13;
        self.continued = continued && !eof;
        if self.continued {
            return true;
        }
        let Some(entry) = parse_entry(&self.line) else {
            return false;
        };
        entries.push(entry);
        self.line.clear();
        true
    }
}

fn parse_entry(line: &[u16]) -> Option<(Vec<u16>, Vec<u16>)> {
    let mut escaped = false;
    let separator = line.iter().position(|&unit| {
        let split = !escaped && (space(unit) || matches!(unit, 61 | 58));
        escaped = !escaped && unit == BACKSLASH;
        split
    });
    let (key, value) = match separator {
        Some(index) => {
            let value = trim_start(&line[index..]);
            let value = if matches!(value.first(), Some(61 | 58)) {
                trim_start(&value[1..])
            } else {
                value
            };
            (&line[..index], value)
        }
        None => (line, &[][..]),
    };
    Some((unescape(key)?, unescape(value)?))
}

fn unescape(text: &[u16]) -> Option<Vec<u16>> {
    let mut result = Vec::with_capacity(text.len());
    let mut chars = text.iter().copied();
    while let Some(unit) = chars.next() {
        if unit != BACKSLASH {
            result.push(unit);
            continue;
        }
        let decoded = match chars.next()? {
            116 => 9,
            110 => 10,
            114 => 13,
            102 => 12,
            117 => {
                let mut value = 0;
                for _ in 0..4 {
                    let digit = char::from_u32(u32::from(chars.next()?))?.to_digit(16)?;
                    value = value * 16 + digit as u16;
                }
                value
            }
            value => value,
        };
        result.push(decoded);
    }
    Some(result)
}

fn trim_start(text: &[u16]) -> &[u16] {
    let start = text
        .iter()
        .position(|&unit| !space(unit))
        .unwrap_or(text.len());
    &text[start..]
}

fn space(unit: u16) -> bool {
    matches!(unit, 9 | 12 | 32)
}

// The two byte encodings selectable at class initialization agree on ASCII.
// Preserve duplicate entries, escaped UTF-16 units and their insertion order.
pub fn pack_bundle(bytes: &[u8], release: u16) -> Option<Vec<u8>> {
    if release >= 9 && !bytes.is_ascii() {
        return None;
    }
    let text: Vec<_> = bytes.iter().copied().map(u16::from).collect();
    let (entries, malformed) = Lines::new(release >= 11).feed(&text, true);
    if malformed {
        return None;
    }
    pack_entries(entries, bytes.len())
}

pub(crate) fn pack_entries(entries: Vec<Entry>, original: usize) -> Option<Vec<u8>> {
    let mut packed = Vec::new();
    for (key, value) in entries {
        for units in [key, value] {
            if units.len() < 255 && units.iter().all(|&unit| unit <= 255) {
                packed.push(units.len() as u8);
                packed.extend(units.into_iter().map(|unit| unit as u8));
            } else {
                packed.push(255);
                packed.extend_from_slice(&u32::try_from(units.len()).ok()?.to_le_bytes());
                packed.extend(units.into_iter().flat_map(u16::to_le_bytes));
            }
        }
    }
    // One final line may omit its line terminator.
    (packed.len() <= original.saturating_add(1)).then_some(packed)
}

pub fn unpack_bundle(mut bytes: &[u8]) -> Option<Vec<Entry>> {
    fn field(input: &mut &[u8]) -> Option<Vec<u16>> {
        let tag = *input.split_off_first()?;
        if tag < 255 {
            return Some(
                input
                    .split_off(..usize::from(tag))?
                    .iter()
                    .copied()
                    .map(u16::from)
                    .collect(),
            );
        }
        let count = u32::from_le_bytes(input.split_off(..4)?.try_into().ok()?) as usize;
        Some(
            input
                .split_off(..count.checked_mul(2)?)?
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect(),
        )
    }
    let mut entries = Vec::new();
    while !bytes.is_empty() {
        entries.push((field(&mut bytes)?, field(&mut bytes)?));
    }
    Some(entries)
}

#[cfg(test)]
mod bundle_tests {
    use super::*;
    #[test]
    fn packed_bundle_round_trip() {
        let data = b"# comment\na=one\na=two\n=\nkey\\ name=\\uD800\\u3042\\u0000\n";
        let packed = pack_bundle(data, 17).unwrap();
        let text: Vec<_> = data.iter().copied().map(u16::from).collect();
        assert_eq!(
            unpack_bundle(&packed).unwrap(),
            Lines::new(true).feed(&text, true).0
        );
        assert!(unpack_bundle(&packed[..packed.len() - 1]).is_none());
        assert!(pack_bundle(b"k=\\u00zz", 17).is_none());
        assert!(pack_bundle(b"k=\xff", 17).is_none());
        assert!(pack_bundle(b"k=\xff", 8).is_some());
    }
}

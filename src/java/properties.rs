//! Shared incremental decoder for java.util.Properties and archive launch settings.
pub type Entry = (Vec<u16>, Vec<u16>);
const BACKSLASH: u16 = 92;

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

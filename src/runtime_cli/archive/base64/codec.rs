//! Byte-level Base64 operations, independent of Wasm arrays.

const BASIC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASIC_DIGITS: [u8; 256] = digits(BASIC);
const URL_DIGITS: [u8; 256] = digits(URL);

const fn digits(alphabet: &[u8; 64]) -> [u8; 256] {
    let mut table = [u8::MAX; 256];
    let mut index = 0;
    while index < alphabet.len() {
        table[alphabet[index] as usize] = index as u8;
        index += 1;
    }
    table
}

pub(super) fn alphabet(url: bool) -> &'static [u8; 64] {
    if url { URL } else { BASIC }
}

pub(super) fn digit(byte: u8, url: bool) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' if !url => 62,
        b'/' if !url => 63,
        b'-' if url => 62,
        b'_' if url => 63,
        _ => return None,
    })
}

pub(super) fn invalid_separator(bytes: &[u8]) -> Option<u8> {
    bytes
        .iter()
        .copied()
        .find(|&byte| byte == b'=' || digit(byte, false).is_some())
}

pub(super) fn encoded_length(
    size: usize,
    padding: bool,
    width: usize,
    newline: usize,
) -> Option<usize> {
    let tail = size % 3;
    let tail = if tail == 0 {
        0
    } else if padding {
        4
    } else {
        tail + 1
    };
    let length = (size / 3).checked_mul(4)?.checked_add(tail)?;
    if width == 0 || length == 0 {
        return Some(length);
    }
    length.checked_add(((length - 1) / width).checked_mul(newline)?)
}

pub(super) fn encode(
    bytes: &[u8],
    url: bool,
    padding: bool,
    width: usize,
    newline: &[u8],
    output: &mut Vec<u8>,
) {
    let alphabet = alphabet(url);
    if width == 0 || newline.is_empty() {
        encode_line(bytes, alphabet, padding, output);
        return;
    }
    let mut lines = bytes.chunks(width / 4 * 3);
    if let Some(first) = lines.next() {
        encode_line(first, alphabet, padding, output);
        for line in lines {
            output.extend_from_slice(newline);
            encode_line(line, alphabet, padding, output);
        }
    }
}

fn encode_line(bytes: &[u8], alphabet: &[u8; 64], padding: bool, output: &mut Vec<u8>) {
    let (triplets, tail) = bytes.as_chunks::<3>();
    let start = output.len();
    output.resize(start + triplets.len() * 4, 0);
    let (quanta, _) = output[start..].as_chunks_mut::<4>();
    for (&[a, b, c], quantum) in triplets.iter().zip(quanta) {
        *quantum = [
            alphabet[(a >> 2) as usize],
            alphabet[((a & 3) << 4 | b >> 4) as usize],
            alphabet[((b & 15) << 2 | c >> 6) as usize],
            alphabet[(c & 63) as usize],
        ];
    }
    if !tail.is_empty() {
        let (encoded, length) = quantum(tail, alphabet, padding);
        output.extend_from_slice(&encoded[..length]);
    }
}

pub(super) fn quantum(group: &[u8], alphabet: &[u8; 64], padding: bool) -> ([u8; 4], usize) {
    let a = group[0];
    let b = group.get(1).copied().unwrap_or(0);
    let c = group.get(2).copied().unwrap_or(0);
    let mut encoded = [
        alphabet[(a >> 2) as usize],
        alphabet[((a & 3) << 4 | b >> 4) as usize],
        b'=',
        b'=',
    ];
    if group.len() > 1 {
        encoded[2] = alphabet[((b & 15) << 2 | c >> 6) as usize];
    }
    if group.len() > 2 {
        encoded[3] = alphabet[(c & 63) as usize];
    }
    (encoded, if padding { 4 } else { group.len() + 1 })
}

pub(super) enum DecodeError {
    TooShort,
    Byte(u8),
    Padding,
    DanglingDigit,
    Trailing(usize),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::TooShort => {
                f.write_str("Input byte[] should at least have 2 bytes for base64 bytes")
            }
            Self::Byte(byte) if byte >= 128 => {
                write!(f, "Illegal base64 character -{:x}", 256 - u16::from(byte))
            }
            Self::Byte(byte) => write!(f, "Illegal base64 character {byte:x}"),
            Self::Padding => f.write_str("Input byte array has wrong 4-byte ending unit"),
            Self::DanglingDigit => f.write_str("Last unit does not have enough valid bits"),
            Self::Trailing(offset) => {
                write!(f, "Input byte array has incorrect ending byte at {offset}")
            }
        }
    }
}

pub(super) fn decoded_length(bytes: &[u8], mime: bool) -> Result<usize, DecodeError> {
    if bytes.len() < 2 {
        return if bytes.is_empty() || mime {
            Ok(0)
        } else {
            Err(DecodeError::TooShort)
        };
    }
    let (length, padding) = if mime {
        let length = bytes
            .iter()
            .copied()
            .take_while(|&byte| byte != b'=')
            .filter(|&byte| digit(byte, false).is_some())
            .count();
        (length, 0)
    } else {
        let padding = bytes
            .iter()
            .rev()
            .take(2)
            .take_while(|&&byte| byte == b'=')
            .count();
        (bytes.len(), padding)
    };
    let padding = if padding == 0 {
        (4 - length % 4) % 4
    } else {
        padding
    };
    Ok(length.div_ceil(4) * 3 - padding)
}

pub(super) fn decode(
    bytes: &[u8],
    url: bool,
    mime: bool,
    base: usize,
    output: &mut Vec<u8>,
) -> Result<(), DecodeError> {
    let mut bits = 0u32;
    let mut digits = 0;
    let prefix = decode_prefix(bytes, url, output);
    let mut source = bytes.iter().copied().enumerate().skip(prefix);
    while let Some((_, byte)) = source.next() {
        if let Some(value) = digit(byte, url) {
            bits = bits << 6 | u32::from(value);
            digits += 1;
            if digits == 4 {
                output.extend_from_slice(&bits.to_be_bytes()[1..]);
                bits = 0;
                digits = 0;
            }
        } else if byte == b'=' {
            if digits == 0 || digits == 2 && !matches!(source.next(), Some((_, b'='))) {
                return Err(DecodeError::Padding);
            }
            break;
        } else if !mime {
            return Err(DecodeError::Byte(byte));
        }
    }
    match digits {
        1 => return Err(DecodeError::DanglingDigit),
        2 => output.push((bits >> 4) as u8),
        3 => output.extend_from_slice(&[(bits >> 10) as u8, (bits >> 2) as u8]),
        _ => {}
    }
    for (index, byte) in source {
        if !mime || digit(byte, url).is_some() {
            return Err(DecodeError::Trailing(base + index + usize::from(mime)));
        }
    }
    Ok(())
}

fn decode_prefix(bytes: &[u8], url: bool, output: &mut Vec<u8>) -> usize {
    let table = if url { &URL_DIGITS } else { &BASIC_DIGITS };
    let mut consumed = 0;
    for &[a, b, c, d] in bytes.as_chunks::<4>().0 {
        let [a, b, c, d] = [
            table[a as usize],
            table[b as usize],
            table[c as usize],
            table[d as usize],
        ];
        if (a | b | c | d) >= 64 {
            break;
        }
        output.extend_from_slice(&[a << 2 | b >> 4, b << 4 | c >> 2, c << 6 | d]);
        consumed += 4;
    }
    consumed
}

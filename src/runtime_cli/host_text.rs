//! Transfers a host string as packed Latin-1 or UTF-16 code units.

pub(super) fn encode(buffer: &mut Vec<u8>, value: &str, compact: bool) -> i32 {
    let latin1 = compact && value.chars().all(|ch| ch <= '\u{ff}');
    buffer.clear();
    if latin1 {
        buffer.extend(value.chars().map(|ch| ch as u8));
    } else {
        buffer.extend(value.encode_utf16().flat_map(u16::to_le_bytes));
    }
    let length = buffer.len() >> usize::from(!compact);
    // The lower bit encodes the OpenJDK compact-string coder.
    ((length as i32) << 1) | i32::from(compact && !latin1)
}

pub(super) fn read_word(buffer: &[u8], offset: i32) -> u64 {
    let mut word = [0; 8];
    if let Some(bytes) = buffer.get(offset as usize..) {
        let count = bytes.len().min(word.len());
        word[..count].copy_from_slice(&bytes[..count]);
    }
    u64::from_le_bytes(word)
}

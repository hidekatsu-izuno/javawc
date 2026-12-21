//! A JAR header record contains member names and the non-default fields of
//! the logical ZIP view. Bodies are independent resources. No ZIP parser is
//! needed to read a member through the classpath.
use super::*;

const LOCAL: &[u8; 4] = b"PK\x03\x04";
const CENTRAL: &[u8; 4] = b"PK\x01\x02";
const END: &[u8; 4] = b"PK\x05\x06";

// Fixed header size and offset of the trailing variable field lengths.
fn layout(tag: u8) -> Option<(&'static [u8; 4], usize, usize, usize)> {
    match tag {
        1 => Some((LOCAL, 30, 26, 2)),
        2 => Some((CENTRAL, 46, 28, 3)),
        3 => Some((END, 22, 20, 1)),
        _ => None,
    }
}

fn tail_len(header: &[u8], offset: usize, count: usize) -> usize {
    header[offset..]
        .chunks_exact(2)
        .take(count)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]) as usize)
        .sum()
}

// Never interpret arbitrary payload bytes as entries. Only runs between
// member spans are eligible. Unknown formats retain the byte-exact view.
pub(super) fn encode(mut input: &[u8]) -> Option<Vec<u8>> {
    let mut plan = Vec::new();
    while !input.is_empty() {
        let tag = match input.get(..4)? {
            sig if sig == LOCAL => 1,
            sig if sig == CENTRAL => 2,
            sig if sig == END => 3,
            _ => return None,
        };
        let (_, fixed, offset, count) = layout(tag)?;
        let header = input.get(..fixed)?;
        let end = fixed + tail_len(header, offset, count);
        plan.push(tag);
        for chunk in header[4..].chunks(8) {
            let mask = chunk
                .iter()
                .enumerate()
                .fold(0u8, |m, (i, &b)| m | (u8::from(b != 0) << i));
            plan.push(mask);
            plan.extend(chunk.iter().copied().filter(|&b| b != 0));
        }
        plan.extend_from_slice(input.get(fixed..end)?);
        input = &input[end..];
    }
    (!plan.is_empty()).then_some(plan)
}

pub(super) fn restore(plan: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut source = Input(plan);
    let mut bytes = Vec::with_capacity(size);
    while !source.0.is_empty() {
        let (sig, fixed, offset, count) =
            layout(source.take(1)?[0]).context("invalid JAR header type")?;
        let start = bytes.len();
        ensure!(start + fixed <= size, "oversized JAR header");
        bytes.extend_from_slice(sig);
        bytes.resize(start + fixed, 0);
        for chunk in bytes[start + 4..].chunks_mut(8) {
            let mask = source.take(1)?[0];
            ensure!(
                (mask as usize) < (1 << chunk.len()),
                "invalid JAR field mask"
            );
            for (i, byte) in chunk.iter_mut().enumerate() {
                if mask & (1 << i) != 0 {
                    *byte = source.take(1)?[0];
                }
            }
        }
        let len = tail_len(&bytes[start..], offset, count);
        ensure!(len <= size - bytes.len(), "oversized JAR name or comment");
        bytes.extend_from_slice(source.take(len)?);
    }
    ensure!(bytes.len() == size, "incomplete JAR headers");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_with_extra_fields_and_comments() -> Result<()> {
        let mut bytes = Vec::new();
        for tag in 1..=3 {
            let (signature, fixed, offset, count) = layout(tag).unwrap();
            let start = bytes.len();
            bytes.extend_from_slice(signature);
            bytes.resize(start + fixed, 0);
            bytes[start + 6] = 42;
            for i in 0..count {
                bytes[start + offset + 2 * i] = 5;
                bytes.extend_from_slice(b"a.txt");
            }
        }
        let plan = encode(&bytes).unwrap();
        assert!(plan.len() < bytes.len());
        assert_eq!(restore(&plan, bytes.len())?, bytes);
        assert!(restore(&plan, bytes.len() - 1).is_err());
        assert!(restore(&plan[..plan.len() - 1], bytes.len()).is_err());
        assert!(encode(&bytes[..bytes.len() - 1]).is_none());
        assert!(restore(&[0], 1).is_err());
        Ok(())
    }
}

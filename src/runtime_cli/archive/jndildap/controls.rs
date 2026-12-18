//! BER for the LDAP paged-results and server-side sort controls.
use super::Value;
use javawc::wasm::archive_runtime::ldap_control::*;

fn append(out: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    out.push(tag);
    if bytes.len() < 128 {
        out.push(bytes.len() as u8);
    } else {
        let length = bytes.len().to_be_bytes();
        let start = length.iter().position(|&b| b != 0).unwrap();
        out.push(0x80 | (length.len() - start) as u8);
        out.extend_from_slice(&length[start..]);
    }
    out.extend_from_slice(bytes);
}

fn sequence(content: &[u8]) -> Value {
    let mut out = Vec::new();
    append(&mut out, 0x30, content);
    Value::Binary(out)
}

fn take<'a>(input: &mut &'a [u8], tag: u8) -> Result<&'a [u8], i32> {
    let [actual, length, rest @ ..] = *input else {
        return Err(1);
    };
    if *actual != tag {
        return Err(1);
    }
    *input = rest;
    let n = if *length < 128 {
        *length as usize
    } else {
        let count = (*length & 127) as usize;
        if !(1..=4).contains(&count) || count > input.len() {
            return Err(1);
        }
        let (len, rest) = input.split_at(count);
        *input = rest;
        len.iter().fold(0usize, |n, &x| n << 8 | x as usize)
    };
    if n > input.len() {
        return Err(1);
    }
    let (val, rest) = input.split_at(n);
    *input = rest;
    Ok(val)
}

pub(super) fn apply(op: i32, index: i32, attr: &str, value: Value) -> Result<(i32, Value), i32> {
    let mut content = Vec::new();
    if op == SORT_KEY {
        append(&mut content, 4, attr.as_bytes());
        if let Value::Text(rule) = value {
            append(&mut content, 0x80, rule.as_bytes());
        }
        if index == 0 {
            append(&mut content, 0x81, &[0xff]);
        }
        return Ok((0, sequence(&content)));
    }
    let Value::Binary(bytes) = value else {
        return Err(1);
    };
    match op {
        PAGE => {
            let encoded = index.to_be_bytes();
            let mut at = 0;
            while at < 3
                && ((encoded[at] == 0 && encoded[at + 1] < 128)
                    || (encoded[at] == 255 && encoded[at + 1] >= 128))
            {
                at += 1;
            }
            append(&mut content, 2, &encoded[at..]);
            append(&mut content, 4, &bytes);
            Ok((0, sequence(&content)))
        }
        SORT => Ok((0, sequence(&bytes))),
        PAGE_RESPONSE | SORT_RESPONSE => {
            let mut body = take(&mut bytes.as_slice(), 0x30)?;
            let number = take(&mut body, if op == PAGE_RESPONSE { 2 } else { 10 })?;
            if !(1..=4).contains(&number.len()) {
                return Err(1);
            }
            // OpenJDK's LDAP BerDecoder treats bit 7 of the first byte
            // as a sign flag for both INTEGER and ENUMERATED responses.
            let magnitude = number[1..]
                .iter()
                .fold(i32::from(number[0] & 0x7f), |n, &x| n << 8 | i32::from(x));
            let n = if number[0] & 0x80 != 0 {
                -magnitude
            } else {
                magnitude
            };
            let data = if op == PAGE_RESPONSE {
                Value::Binary(take(&mut body, 4)?.to_vec())
            } else if body.first() == Some(&0x80) {
                Value::Text(String::from_utf8_lossy(take(&mut body, 0x80)?).into_owned())
            } else {
                Value::Binary(Vec::new())
            };
            Ok((n, data))
        }
        _ => Err(1),
    }
}

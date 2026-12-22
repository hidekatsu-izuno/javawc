//! Class metadata for the resource and late-link tables. A resource has no
//! executable method bodies. Only the late linker needs instruction operands,
//! exception tables and verifier information for a fresh defining loader.
use super::{Context, Reader, Result, bail, ensure};

const DECLARATION: u8 = 0;
const IMPLEMENTATION: u8 = 1;

fn constant_width(tag: u8) -> Result<usize> {
    Ok(match tag {
        3 | 4 | 9..=12 | 17 | 18 => 4,
        5 | 6 => 8,
        7 | 8 | 16 | 19 | 20 => 2,
        15 => 3,
        _ => bail!("unknown constant pool tag {tag}"),
    })
}

// Keep the constant tags and literal/reference data in separate columns.
// Preserve JVM indices, since annotations and vendor attributes use them.
pub(crate) fn encode(bytes: &[u8], implementation: bool) -> Result<Vec<u8>> {
    let mut input = Reader::new(bytes);
    ensure!(input.u32()? == 0xcafebabe, "invalid class resource");
    let version = input.bytes(4)?;
    let count = input.u16()?;
    let mut tags = Vec::new();
    let mut values = Vec::new();
    let mut code_names = Vec::new();
    let mut index = 1;
    while index < count {
        let tag = input.u8()?;
        tags.push(tag);
        if tag == 1 {
            let len = input.u16()?;
            let text = input.bytes(usize::from(len))?;
            if text == b"Code" {
                code_names.push(index);
            }
            values.extend(len.to_be_bytes());
            values.extend(text);
        } else {
            values.extend(input.bytes(constant_width(tag)?)?);
        }
        index = index
            .checked_add(if matches!(tag, 5 | 6) { 2 } else { 1 })
            .context("invalid constant pool index")?;
    }
    ensure!(index == count, "invalid constant pool");
    let mut out = vec![if implementation {
        IMPLEMENTATION
    } else {
        DECLARATION
    }];
    out.extend(version);
    out.extend(count.to_be_bytes());
    out.extend(u16::try_from(tags.len())?.to_be_bytes());
    out.extend(tags);
    out.extend(values);
    // Class, interfaces and fields, followed by method descriptors.
    let start = input.offset();
    input.bytes(6)?;
    let n = input.u16()?;
    input.bytes(usize::from(n) * 2)?;
    for _ in 0..input.u16()? {
        input.bytes(6)?;
        skip_attributes(&mut input)?;
    }
    let methods = input.u16()?;
    let mut descriptors = bytes[start..input.offset()].to_vec();
    let mut attrs = Vec::new();
    for _ in 0..methods {
        descriptors.extend(input.bytes(6)?);
        let n = input.u16()?;
        descriptors.extend(n.to_be_bytes());
        for _ in 0..n {
            let name = input.u16()?;
            let len = input.u32()?;
            let value = input.bytes(len as usize)?;
            attrs.extend(name.to_be_bytes());
            if !code_names.contains(&name) {
                attrs.push(0);
                attrs.extend(len.to_be_bytes());
                attrs.extend(value);
            } else if implementation {
                attrs.push(1);
                encode_instructions(value, &mut attrs)?;
            } else {
                // Recreate the return/throw used by bound_declaration_stub.
                let mut code = Reader::new(value);
                let stack = code.u16()?;
                let locals = code.u16()?;
                let len = code.u32()?;
                let op = code.bytes(len as usize)?;
                ensure!(
                    matches!((stack, op), (0, [0xb1]) | (1, [1, 0xbf])) && code.u32()? == 0,
                    "unexpected virtual method body"
                );
                code.finish()?;
                attrs.push(2 + stack as u8);
                attrs.extend(locals.to_be_bytes());
            }
        }
    }
    out.extend(u32::try_from(descriptors.len())?.to_be_bytes());
    out.extend(descriptors);
    out.extend(attrs);
    let start = input.offset();
    skip_attributes(&mut input)?;
    input.finish()?;
    out.extend(&bytes[start..]);
    Ok(out)
}

fn skip_attributes(input: &mut Reader<'_>) -> Result<()> {
    for _ in 0..input.u16()? {
        input.u16()?;
        let len = input.u32()?;
        input.bytes(len as usize)?;
    }
    Ok(())
}

// Decouple opcodes from their operands for late compilation. Switch tables
// include the original alignment padding because their targets are PC-relative.
pub(crate) fn operands(input: &mut Reader<'_>, op: u8, pc: usize) -> Result<()> {
    let n = match op {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 1,
        0x11
        | 0x13
        | 0x14
        | 0x84
        | 0x99..=0xa8
        | 0xb2..=0xb8
        | 0xbb
        | 0xbd
        | 0xc0
        | 0xc1
        | 0xc6
        | 0xc7 => 2,
        0xc5 => 3,
        0xb9 | 0xba | 0xc8 | 0xc9 => 4,
        0xc4 => {
            if input.u8()? == 0x84 {
                4
            } else {
                2
            }
        }
        0xaa | 0xab => {
            input.bytes(3 - (pc & 3))?;
            input.u32()?;
            if op == 0xaa {
                let low = input.u32()? as i32;
                let high = input.u32()? as i32;
                usize::try_from((i64::from(high) - i64::from(low) + 1) * 4)?
            } else {
                usize::try_from(input.u32()?)?
                    .checked_mul(8)
                    .context("oversized switch")?
            }
        }
        _ => 0,
    };
    input.bytes(n)?;
    Ok(())
}

fn encode_instructions(bytes: &[u8], out: &mut Vec<u8>) -> Result<()> {
    let mut input = Reader::new(bytes);
    out.extend(input.bytes(4)?);
    let len = input.u32()?;
    let body = input.bytes(len as usize)?;
    let mut instructions = Reader::new(body);
    let mut ops = Vec::new();
    let mut args = Vec::new();
    while !instructions.is_empty() {
        let pc = instructions.offset();
        let op = instructions.u8()?;
        operands(&mut instructions, op, pc)?;
        ops.push(op);
        args.extend(&body[pc + 1..instructions.offset()]);
    }
    for stream in [&ops[..], &args[..], &bytes[input.offset()..]] {
        out.extend(u32::try_from(stream.len())?.to_be_bytes());
        out.extend(stream);
    }
    Ok(())
}

fn field<'a>(input: &mut Reader<'a>) -> Result<&'a [u8]> {
    let n = input.u32()?;
    input.bytes(n as usize)
}

fn decode_instructions(input: &mut Reader<'_>, out: &mut Vec<u8>) -> Result<()> {
    let header = input.bytes(4)?;
    let ops = field(input)?;
    let args = field(input)?;
    let tail = field(input)?;
    let len = u32::try_from(ops.len() + args.len())?;
    out.extend(u32::try_from(8 + len as usize + tail.len())?.to_be_bytes());
    out.extend(header);
    out.extend(len.to_be_bytes());
    let mut operands_in = Reader::new(args);
    for (index, &op) in ops.iter().enumerate() {
        let start = operands_in.offset();
        operands(&mut operands_in, op, index + start)?;
        out.push(op);
        out.extend(&args[start..operands_in.offset()]);
    }
    operands_in.finish()?;
    out.extend(tail);
    Ok(())
}

pub(crate) fn materialize(data: &[u8], implementation: bool) -> Result<Vec<u8>> {
    let mut input = Reader::new(data);
    ensure!(
        input.u8()? == u8::from(implementation),
        "wrong class image kind"
    );
    let mut out = 0xcafebabeu32.to_be_bytes().to_vec();
    out.extend(input.bytes(6)?);
    let count = input.u16()?;
    for &tag in input.bytes(usize::from(count))? {
        out.push(tag);
        if tag == 1 {
            let len = input.u16()?;
            out.extend(len.to_be_bytes());
            out.extend(input.bytes(usize::from(len))?);
        } else {
            out.extend(input.bytes(constant_width(tag)?)?);
        }
    }
    let descriptors = field(&mut input)?;
    let mut members = Reader::new(descriptors);
    members.bytes(6)?;
    let n = members.u16()?;
    members.bytes(usize::from(n) * 2)?;
    for _ in 0..members.u16()? {
        members.bytes(6)?;
        skip_attributes(&mut members)?;
    }
    let methods = members.u16()?;
    out.extend(&descriptors[..members.offset()]);
    for _ in 0..methods {
        out.extend(members.bytes(6)?);
        let count = members.u16()?;
        out.extend(count.to_be_bytes());
        for _ in 0..count {
            out.extend(input.bytes(2)?);
            match input.u8()? {
                0 => {
                    let value = field(&mut input)?;
                    out.extend((value.len() as u32).to_be_bytes());
                    out.extend(value);
                }
                1 if implementation => decode_instructions(&mut input, &mut out)?,
                kind @ (2 | 3) if !implementation => {
                    let op: &[u8] = if kind == 2 { &[0xb1] } else { &[1, 0xbf] };
                    out.extend((12 + op.len() as u32).to_be_bytes());
                    out.extend(u16::from(kind - 2).to_be_bytes());
                    out.extend(input.bytes(2)?);
                    out.extend((op.len() as u32).to_be_bytes());
                    out.extend(op);
                    out.extend([0; 4]);
                }
                _ => bail!("invalid method image"),
            }
        }
    }
    members.finish()?;
    let start = input.offset();
    skip_attributes(&mut input)?;
    input.finish()?;
    out.extend(&data[start..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_switch_and_wide_operands_for_the_late_linker() -> Result<()> {
        let mut code = vec![0xc4, 0x84, 0x12, 0x34, 0x00, 0x01, 0x1a, 0xaa];
        for word in [4i32, -1, 0, 7, 8] {
            code.extend(word.to_be_bytes());
        }
        code.extend([0xab, 0, 0, 0]);
        for word in [5i32, 1, 111, 5] {
            code.extend(word.to_be_bytes());
        }
        code.extend([0xb9, 0x01, 0x02, 0x01, 0, 0xb1]);
        let mut value = vec![0, 4, 1, 0];
        value.extend((code.len() as u32).to_be_bytes());
        value.extend(&code);
        value.extend([0; 4]);
        let mut plan = Vec::new();
        encode_instructions(&value, &mut plan)?;
        assert!(!plan.windows(code.len()).any(|w| w == code));
        let mut restored = Vec::new();
        let mut input = Reader::new(&plan);
        decode_instructions(&mut input, &mut restored)?;
        input.finish()?;
        assert_eq!(restored[4..], value);
        Ok(())
    }
}

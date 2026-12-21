//! Measure the payload independently of attribute_length for ClassFile.verify.
//! Every cursor is bounded by the declared payload. Nested attribute tables
//! contribute their declared sizes and are checked separately by the decoder.
use super::Reader;
use anyhow::{Result, bail, ensure};

fn rows(r: &mut Reader<'_>, width: usize) -> Result<()> {
    let count = usize::from(r.u16()?);
    r.bytes(count * width)?;
    Ok(())
}

fn attributes(r: &mut Reader<'_>) -> Result<()> {
    for _ in 0..r.u16()? {
        r.u16()?;
        let length = r.u32()? as usize;
        r.bytes(length)?;
    }
    Ok(())
}

fn verification_types(r: &mut Reader<'_>, count: u16) -> Result<()> {
    for _ in 0..count {
        match r.u8()? {
            0..=6 => {}
            7 | 8 => {
                r.u16()?;
            }
            _ => bail!("invalid verification type"),
        }
    }
    Ok(())
}

fn stack_maps(r: &mut Reader<'_>) -> Result<()> {
    for _ in 0..r.u16()? {
        let tag = r.u8()?;
        if tag >= 247 {
            r.u16()?;
        }
        match tag {
            0..=63 | 248..=251 => {}
            64..=127 | 247 => verification_types(r, 1)?,
            252..=254 => verification_types(r, u16::from(tag - 251))?,
            255 => {
                for _ in 0..2 {
                    let count = r.u16()?;
                    verification_types(r, count)?;
                }
            }
            _ => bail!("invalid stack map frame"),
        }
    }
    Ok(())
}

fn annotation(r: &mut Reader<'_>, depth: usize) -> Result<()> {
    r.u16()?;
    for _ in 0..r.u16()? {
        r.u16()?;
        element(r, depth)?;
    }
    Ok(())
}

fn element(r: &mut Reader<'_>, depth: usize) -> Result<()> {
    ensure!(depth < 128, "annotation nesting limit");
    match r.u8()? {
        b'@' => annotation(r, depth + 1)?,
        b'[' => {
            for _ in 0..r.u16()? {
                element(r, depth + 1)?;
            }
        }
        b'e' => {
            r.bytes(4)?;
        }
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b's' | b'c' => {
            r.u16()?;
        }
        _ => bail!("invalid annotation element"),
    }
    Ok(())
}

fn type_target(r: &mut Reader<'_>) -> Result<()> {
    let size = match r.u8()? {
        0 | 1 | 0x16 => 1,
        0x10..=0x12 | 0x17 | 0x42..=0x46 => 2,
        0x13..=0x15 => 0,
        0x40 | 0x41 => {
            rows(r, 6)?;
            0
        }
        0x47..=0x4b => 3,
        _ => bail!("invalid type annotation target"),
    };
    r.bytes(size)?;
    let path = usize::from(r.u8()?);
    r.bytes(path * 2)?;
    Ok(())
}

pub(super) fn measure(name: &str, payload: &[u8]) -> Result<usize> {
    let mut r = Reader::new(payload);
    match name {
        "Deprecated" | "Synthetic" => return Ok(0),
        "CompilationID" | "ConstantValue" | "ModuleMainClass" | "ModuleResolution"
        | "ModuleTarget" | "NestHost" | "Signature" | "SourceFile" | "SourceID" => return Ok(2),
        "EnclosingMethod" => return Ok(4),
        "Exceptions" | "ModulePackages" | "NestMembers" | "PermittedSubclasses" => rows(&mut r, 2)?,
        "LineNumberTable" => rows(&mut r, 4)?,
        "InnerClasses" => rows(&mut r, 8)?,
        "LocalVariableTable" | "LocalVariableTypeTable" => rows(&mut r, 10)?,
        "CharacterRangeTable" => rows(&mut r, 14)?,
        "MethodParameters" => return Ok(1 + usize::from(r.u8()?) * 4),
        "BootstrapMethods" => {
            for _ in 0..r.u16()? {
                r.u16()?;
                rows(&mut r, 2)?;
            }
        }
        "Code" => {
            r.bytes(4)?;
            let n = r.u32()? as usize;
            r.bytes(n)?;
            rows(&mut r, 8)?;
            attributes(&mut r)?;
        }
        "Record" => {
            for _ in 0..r.u16()? {
                r.bytes(4)?;
                attributes(&mut r)?;
            }
        }
        "Module" => {
            r.bytes(6)?;
            rows(&mut r, 6)?;
            for _ in 0..2 {
                for _ in 0..r.u16()? {
                    r.bytes(4)?;
                    rows(&mut r, 2)?;
                }
            }
            rows(&mut r, 2)?;
            for _ in 0..r.u16()? {
                r.u16()?;
                rows(&mut r, 2)?;
            }
        }
        "ModuleHashes" => {
            r.u16()?;
            for _ in 0..r.u16()? {
                r.u16()?;
                rows(&mut r, 1)?;
            }
        }
        "StackMapTable" => stack_maps(&mut r)?,
        "AnnotationDefault" => element(&mut r, 0)?,
        "RuntimeVisibleAnnotations"
        | "RuntimeInvisibleAnnotations"
        | "RuntimeVisibleTypeAnnotations"
        | "RuntimeInvisibleTypeAnnotations"
        | "RuntimeVisibleParameterAnnotations"
        | "RuntimeInvisibleParameterAnnotations" => {
            let parameters = if name.ends_with("ParameterAnnotations") {
                r.u8()?
            } else {
                1
            };
            for _ in 0..parameters {
                for _ in 0..r.u16()? {
                    if name.ends_with("TypeAnnotations") {
                        type_target(&mut r)?;
                    }
                    annotation(&mut r, 0)?;
                }
            }
        }
        _ => return Ok(payload.len()),
    }
    Ok(r.offset())
}

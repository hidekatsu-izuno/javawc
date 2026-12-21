//! Collapse complete primitive initializers within a single basic block.
//! The array never escapes between newarray and the last store. Every matched
//! instruction has a known stack effect and none can throw after allocation.
use super::{Component, Op};
use crate::java::classfile::Number;

#[cfg(test)]
thread_local! {
    static DISABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn recognize(
    tail: &[(usize, Op)],
    component: Component,
    count: i32,
    stack_room: usize,
) -> Option<Vec<u8>> {
    #[cfg(test)]
    if DISABLED.get() {
        return None;
    }
    let Component::Primitive(kind) = component else {
        return None;
    };
    let count = usize::try_from(count).ok()?;
    // Even a double array costs less than the per-element Wasm store checks
    // for this many elements. Avoid a data segment for tiny initializers.
    if count < 8 || count > tail.len() / 4 {
        return None;
    }
    let width = match kind {
        b'B' | b'Z' => 1,
        b'C' | b'S' => 2,
        b'I' | b'F' => 4,
        b'J' | b'D' => 8,
        _ => return None,
    };
    // dup adds one reference, followed by the index and a category 1/2 value.
    if stack_room < 3 + usize::from(width == 8) {
        return None;
    }
    let mut data = Vec::new();
    for (i, group) in tail[..4 * count].chunks_exact(4).enumerate() {
        let [
            (
                _,
                Op::Duplicate {
                    width: 1,
                    beneath: 0,
                },
            ),
            (_, Op::Constant(Number::Int(index))),
            (_, Op::Constant(number)),
            (
                _,
                Op::ArrayAccess {
                    element,
                    write: true,
                },
            ),
        ] = group
        else {
            return None;
        };
        if *index != i as i32 || element.verify(component).is_err() {
            return None;
        }
        if i == 0 {
            data.reserve_exact(width * count);
        }
        match (kind, *number) {
            (b'Z', Number::Int(n)) => data.push((n & 1) as u8),
            (b'B', Number::Int(n)) => data.push(n as u8),
            (b'C' | b'S', Number::Int(n)) => data.extend((n as u16).to_le_bytes()),
            (b'I', Number::Int(n)) => data.extend(n.to_le_bytes()),
            (b'J', Number::Long(n)) => data.extend(n.to_le_bytes()),
            (b'F', Number::Float(bits)) => data.extend(bits.to_le_bytes()),
            (b'D', Number::Double(bits)) => data.extend(bits.to_le_bytes()),
            _ => return None,
        }
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::super::Element;
    use super::*;

    #[test]
    #[ignore = "set JAVAWC_MEASURE_DIR to a directory containing app.war"]
    fn measure_primitive_literal_war() -> anyhow::Result<()> {
        use crate::java::{JavaVersion, binary_archive::BinaryArchive};
        use crate::wasm::bytecode::link::compile_binary_web_archive;
        use flate2::{Compression, write::DeflateEncoder};
        use std::{fs::File, io::Write, path::PathBuf};
        let path = PathBuf::from(std::env::var_os("JAVAWC_MEASURE_DIR").unwrap()).join("app.war");
        let target = JavaVersion::Java25;
        for disabled in [true, false] {
            let archive = BinaryArchive::open(File::open(&path)?, target, true)?;
            DISABLED.set(disabled);
            let result = compile_binary_web_archive(archive, target, false, None, true);
            DISABLED.set(false);
            let bytes = result?;
            let mut encoder = DeflateEncoder::new(std::io::sink(), Compression::default());
            encoder.write_all(&bytes)?;
            encoder.try_finish()?;
            println!(
                "primitive literal optimization {}: {} bytes, Deflate {} bytes",
                !disabled,
                bytes.len(),
                encoder.total_out()
            );
        }
        Ok(())
    }

    fn stores(value: Number, element: u8) -> Vec<(usize, Op)> {
        (0..8)
            .flat_map(|i| {
                [
                    Op::Duplicate {
                        width: 1,
                        beneath: 0,
                    },
                    Op::Constant(Number::Int(i)),
                    Op::Constant(value),
                    Op::ArrayAccess {
                        element: Element::Primitive(element),
                        write: true,
                    },
                ]
            })
            .enumerate()
            .collect()
    }

    #[test]
    fn primitive_literal_requires_proven_stack_and_stores() {
        let ty = Component::Primitive(b'I');
        let mut ops = stores(Number::Int(1), b'I');
        assert!(recognize(&ops, ty, 8, 3).is_some());
        assert!(recognize(&ops, ty, 8, 2).is_none());
        assert!(recognize(&ops[..31], ty, 8, 3).is_none());
        assert!(recognize(&ops, ty, -1, 3).is_none());
        assert!(recognize(&ops, Component::Primitive(b'C'), 8, 3).is_none());
        ops[29].1 = Op::Constant(Number::Int(8));
        assert!(recognize(&ops, ty, 8, 3).is_none());
        ops[29].1 = Op::Constant(Number::Int(0));
        assert!(recognize(&ops, ty, 8, 3).is_none());
    }

    #[test]
    fn primitive_literal_preserves_bits_and_narrows_boolean() {
        let bits = 0xfff8000000000011u64;
        let doubles = stores(Number::Double(bits), b'D');
        let double = Component::Primitive(b'D');
        assert!(recognize(&doubles, double, 8, 3).is_none());
        assert_eq!(
            recognize(&doubles, double, 8, 4).unwrap(),
            bits.to_le_bytes().repeat(8)
        );
        let booleans = stores(Number::Int(-2), b'B');
        assert_eq!(
            recognize(&booleans, Component::Primitive(b'Z'), 8, 3).unwrap(),
            [0; 8]
        );
    }
}

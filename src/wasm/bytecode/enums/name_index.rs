//! Narrow Enum.valueOf candidates with one UTF-16 read. The final comparison
//! always checks the complete name and returns the original static field.
use super::*;
use crate::wasm::bytecode::standard;
use std::borrow::Cow;

type Constant = (u32, u32);

pub(super) fn emit<R: Read + Seek>(
    constants: &[Constant],
    linker: &Linker<R>,
    input: u32,
    equals: u32,
    code: &mut Vec<W<'static>>,
) {
    if constants.len() >= 16
        && let Some(string) = linker.classes.loaded("java/lang/String")
        && let Some(chars) = linker.classes.loaded("[C")
        && let Some(names) = constants
            .iter()
            .map(|&(id, _)| linker.literal_units(id))
            .collect::<Option<Vec<_>>>()
        && let Some((index, mask)) = discriminator(&names)
    {
        let mut buckets = vec![Vec::new(); mask + 1];
        for (name, &pair) in names.iter().zip(constants) {
            buckets[usize::from(name[index]) & mask].push(pair);
        }
        // An input shorter than the selected position cannot match any name.
        code.push(W::Block(BlockType::Empty));
        code.push(W::LocalGet(input));
        code.extend(standard::backing(string, chars));
        code.extend([
            W::ArrayLen,
            W::I32Const(index as i32),
            W::I32LeU,
            W::BrIf(0),
        ]);
        for _ in &buckets {
            code.push(W::Block(BlockType::Empty));
        }
        code.push(W::LocalGet(input));
        code.extend(standard::backing(string, chars));
        code.extend([
            W::I32Const(index as i32),
            W::ArrayGetU(chars),
            W::I32Const(mask as i32),
            W::I32And,
            W::BrTable(
                Cow::Owned((0..buckets.len() as u32).collect()),
                buckets.len() as u32,
            ),
        ]);
        for (depth, bucket) in buckets.iter().rev().enumerate().rev() {
            code.push(W::End);
            compare(bucket, input, equals, code);
            if depth != 0 {
                code.push(W::Br(depth as u32));
            }
        }
        code.push(W::End);
    } else {
        compare(constants, input, equals, code);
    }
}

fn compare(constants: &[Constant], input: u32, equals: u32, code: &mut Vec<W<'static>>) {
    for &(name, global) in constants {
        code.extend([
            W::LocalGet(input),
            W::Call(name),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::GlobalGet(global),
            W::Return,
            W::End,
        ]);
    }
}

fn discriminator(names: &[&[u16]]) -> Option<(usize, usize)> {
    let width = names.iter().map(|s| s.len()).min()?.min(32);
    let mask = (names.len() / 2).next_power_of_two().min(64) - 1;
    let mut best = None;
    let mut score = usize::MAX;
    for index in 0..width {
        let mut counts = [0usize; 64];
        for name in names {
            counts[usize::from(name[index]) & mask] += 1;
        }
        let cost = counts.iter().map(|n| n * n).sum();
        if cost < score && counts.iter().all(|&n| n <= names.len() / 2) {
            score = cost;
            best = Some((index, mask));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::discriminator;

    #[test]
    fn only_indexes_positions_present_in_all_names() {
        let names: Vec<Vec<_>> = (0..32)
            .map(|i| format!("K{:02}", i).encode_utf16().collect())
            .collect();
        let mut units: Vec<_> = names.iter().map(Vec::as_slice).collect();
        assert_eq!(discriminator(&units), Some((2, 15)));
        units.push(&[75]);
        assert_eq!(discriminator(&units), None);
    }
}

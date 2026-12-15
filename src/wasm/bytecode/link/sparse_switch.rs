//! A private, lazily initialized perfect hash for large lookupswitch sites.
//! A full key comparison after hashing rejects every non-member.
use super::*;

const FIRST: u32 = 0x9e37_79b9;

fn hash(key: i32, multiplier: u32, size: usize) -> usize {
    let mixed = key as u32 ^ ((key as u32) >> 16);
    ((u64::from(mixed.wrapping_mul(multiplier)) * size as u64) >> 32) as usize
}

fn build(pairs: &[(i32, i32)]) -> Option<Vec<i32>> {
    let n = pairs.len();
    if n < 512 {
        return None;
    }
    let count = n.div_ceil(2);
    let mut groups = vec![Vec::new(); count];
    for &(key, label) in pairs {
        let group = &mut groups[hash(key, FIRST, count)];
        if group.len() >= 10 {
            return None;
        }
        group.push((key, label));
    }
    let mut order: Vec<_> = (0..count).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(groups[i].len()));
    let mut words = vec![0; count + 2 * n];
    let mut used = vec![false; n];
    let mut free = 0;
    let mut budget = n * 64;
    let mut slots = Vec::with_capacity(10);
    for i in order {
        let group = &groups[i];
        if group.is_empty() {
            break;
        }
        slots.clear();
        if group.len() == 1 {
            while used[free] {
                free += 1;
            }
            words[i] = !(free as i32);
            slots.push(free);
        } else {
            // Bound the total search across all buckets even for hostile keys.
            let seed = (1u32..=512).find(|&attempt| {
                if budget == 0 {
                    return false;
                }
                budget -= 1;
                let seed = attempt.wrapping_mul(0x6a09_e667) & 0x7fff_ffff;
                slots.clear();
                for &(key, _) in group {
                    let pos = hash(key, seed, n);
                    if used[pos] || slots.contains(&pos) {
                        return false;
                    }
                    slots.push(pos);
                }
                true
            })?;
            words[i] = (seed.wrapping_mul(0x6a09_e667) & 0x7fff_ffff) as i32;
        }
        for (&pos, &(key, label)) in slots.iter().zip(group) {
            used[pos] = true;
            let offset = count + pos * 2;
            words[offset] = key;
            words[offset + 1] = label;
        }
    }
    Some(words)
}

impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn sparse_switch(
        &mut self,
        pairs: &[(i32, i32)],
        selector: u32,
        default: i32,
        code: &mut Vec<W<'static>>,
    ) -> bool {
        let Some(words) = build(pairs) else {
            return false;
        };
        let Some(array) = self.classes.loaded("[I") else {
            return false;
        };
        #[cfg(test)]
        if !super::super::measure_aot::SWITCH.enabled() {
            return false;
        }
        let global = self.global(Value::Ref(array));
        let data = self.passive_data(words.iter().flat_map(|v| v.to_le_bytes()).collect());
        let function = self.request(Task::SparseSwitch(array));
        code.extend([
            W::GlobalGet(global),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::I32Const(words.len() as i32),
            W::ArrayNewData {
                array_type_index: array,
                array_data_index: data,
            },
            W::GlobalSet(global),
            W::End,
            W::GlobalGet(global),
            W::LocalGet(selector),
            W::I32Const(pairs.len().div_ceil(2) as i32),
            W::I32Const(pairs.len() as i32),
            W::I32Const(default),
            W::Call(function),
        ]);
        true
    }
}

pub(super) fn helper(array: u32) -> (Signature, Body) {
    use Value::{Int, Ref};
    let signature = Signature {
        params: vec![Ref(array), Int, Int, Int, Int],
        result: Some(Int),
    };
    let table = || [W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(array))];
    let hash = |seed, size| {
        [
            W::LocalGet(6),
            seed,
            W::I32Mul,
            W::I64ExtendI32U,
            W::LocalGet(size),
            W::I64ExtendI32U,
            W::I64Mul,
            W::I64Const(32),
            W::I64ShrU,
            W::I32WrapI64,
        ]
    };
    let mut code = vec![
        W::LocalGet(1),
        W::LocalGet(1),
        W::I32Const(16),
        W::I32ShrU,
        W::I32Xor,
        W::LocalSet(6),
    ];
    code.extend(table());
    code.extend(hash(W::I32Const(FIRST as i32), 2));
    code.extend([
        W::ArrayGet(array),
        W::LocalTee(5),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(5),
        W::I32Const(-1),
        W::I32Xor,
        W::Else,
    ]);
    code.extend(hash(W::LocalGet(5), 3));
    code.extend([
        W::End,
        W::I32Const(1),
        W::I32Shl,
        W::LocalGet(2),
        W::I32Add,
        W::LocalSet(5),
    ]);
    code.extend(table());
    code.extend([
        W::LocalGet(5),
        W::ArrayGet(array),
        W::LocalGet(1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend(table());
    code.extend([
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(array),
        W::Else,
        W::LocalGet(4),
        W::End,
        W::End,
    ]);
    (signature, Body::new(vec![ValType::I32; 2], code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_reaches_its_original_label() {
        for n in [512usize, 513, 1024, 2047] {
            let pairs: Vec<_> = (0..n)
                .map(|i| ((i as i32).wrapping_mul(0x3210_abcd), (i % 23) as i32))
                .collect();
            let words = build(&pairs).unwrap_or_else(|| panic!("failed for n={n}"));
            let count = n.div_ceil(2);
            assert_eq!(words.len(), count + 2 * n);
            for (key, label) in pairs {
                let seed = words[hash(key, FIRST, count)];
                let slot = if seed < 0 {
                    !seed as usize
                } else {
                    hash(key, seed as u32, n)
                };
                let start = count + 2 * slot;
                assert_eq!(&words[start..start + 2], &[key, label]);
            }
        }
    }

    #[test]
    fn fall_back_for_small_and_pathological_groups() {
        assert!(build(&[(0, 10); 511]).is_none());
        let pairs: Vec<_> = (0..)
            .filter(|&key| hash(key, FIRST, 256) == 0)
            .take(512)
            .map(|key| (key, 1))
            .collect();
        assert!(build(&pairs).is_none());
    }
}

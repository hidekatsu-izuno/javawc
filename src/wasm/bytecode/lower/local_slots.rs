//! Reuse physical Wasm slots only for values confined to one straight-line region.
use super::{Locals, ValType, W};

#[derive(Clone, Copy, Default)]
struct Lifetime {
    region: Option<usize>,
    last: Option<usize>,
    read: bool,
    slot: Option<u32>,
}

pub(super) fn optimize(
    locals: &mut Locals,
    code: &mut Vec<W<'static>>,
    entry: &mut usize,
    loops: &mut [usize],
    lines: &mut Vec<(usize, i32)>,
) {
    // Wasm branches target structured boundaries. No branch can enter
    // between two adjacent local instructions. A tee keeps the value on
    // the stack and compact removes even the tee if no other read remains.
    let mut changed = false;
    for pos in 1..code.len() {
        if let W::LocalGet(i) = code[pos]
            && matches!(code[pos - 1], W::LocalSet(j) if i == j)
        {
            code[pos - 1] = W::LocalTee(i);
            code[pos] = W::Nop;
            changed = true;
        }
    }
    if !compact(locals, code) && !changed {
        return;
    }

    // Map positions in a single pass, retaining the last source line
    // when multiple Java bytecodes now start at the same instruction.
    let mut src = 0;
    let mut dst = 0;
    let mut line = 0;
    let mut header = 0;
    code.retain(|op| {
        if *entry == src {
            *entry = dst;
        }
        while header < loops.len() && loops[header] == src {
            loops[header] = dst;
            header += 1;
        }
        while line < lines.len() && lines[line].0 == src {
            lines[line].0 = dst;
            line += 1;
        }
        src += 1;
        let keep = !matches!(op, W::Nop);
        dst += usize::from(keep);
        keep
    });
    lines.dedup_by(|later, earlier| {
        if earlier.0 != later.0 {
            return false;
        }
        earlier.1 = later.1;
        true
    });
}

fn compact(locals: &mut Locals, code: &mut [W<'static>]) -> bool {
    let params = locals.params;
    if locals.extra.is_empty() {
        return false;
    }
    let mut removed_tee = false;
    let mut ranges = vec![Lifetime::default(); locals.extra.len()];
    let mut region = 0;
    for (pos, op) in code.iter().enumerate() {
        match *op {
            W::LocalGet(i) | W::LocalSet(i) | W::LocalTee(i) if i >= params => {
                let range = &mut ranges[(i - params) as usize];
                let read = matches!(op, W::LocalGet(_));
                if range.last.is_none() && !read {
                    range.region = Some(region);
                } else if range.region != Some(region) {
                    // May depend on the implicit default, another predecessor,
                    // a catch target or a value carried around the dispatch loop.
                    range.region = None;
                }
                range.last = Some(pos);
                range.read |= read;
            }
            W::Loop(_)
            | W::Block(_)
            | W::If(_)
            | W::Else
            | W::End
            | W::TryTable(..)
            | W::Try(_)
            | W::Catch(_)
            | W::CatchAll
            | W::Delegate(_) => region += 1,
            _ => {}
        }
    }

    let mut free: [Vec<u32>; 5] = Default::default();
    let mut slots = Vec::with_capacity(locals.extra.len());
    for (pos, op) in code.iter_mut().enumerate() {
        let (W::LocalGet(i) | W::LocalSet(i) | W::LocalTee(i)) = op else {
            continue;
        };
        let Some(index) = i.checked_sub(params) else {
            continue;
        };
        let range = &mut ranges[index as usize];
        if !range.read {
            // Preserve the producer (including exceptions) and instruction
            // positions used by stack traces and scheduler loop entries.
            *op = if matches!(op, W::LocalSet(_)) {
                W::Drop
            } else {
                removed_tee = true;
                W::Nop
            };
            continue;
        }
        let ty = locals.extra[index as usize];
        let available = &mut free[match ty {
            ValType::I32 => 0,
            ValType::I64 => 1,
            ValType::F32 => 2,
            ValType::F64 => 3,
            ValType::Ref(wasm_encoder::RefType::EQREF) => 4,
            _ => unreachable!("unexpected Java local type"),
        }];
        *i = *range.slot.get_or_insert_with(|| {
            if range.region.is_some()
                && let Some(slot) = available.pop()
            {
                return slot;
            }
            let slot = params + slots.len() as u32;
            slots.push(ty);
            slot
        });
        if range.region.is_some() && range.last == Some(pos) {
            available.push(*i);
        }
    }
    locals.extra = slots;
    removed_tee
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_encoder::BlockType;

    #[test]
    fn forwards_values_and_moves_debug_and_loop_positions() {
        let mut locals = Locals {
            indices: Default::default(),
            extra: vec![ValType::I32; 2],
            params: 0,
        };
        let mut code = vec![
            W::I32Const(3),
            W::LocalSet(0),
            W::LocalGet(0),
            W::LocalSet(1),
            W::LocalGet(1),
            W::Drop,
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::Drop,
            W::End,
            W::End,
        ];
        let mut lines = vec![(0, 8), (2, 9), (3, 10), (7, 11)];
        let mut loops = [7];
        let mut entry = 1;
        optimize(&mut locals, &mut code, &mut entry, &mut loops, &mut lines);
        assert_eq!(locals.extra, [ValType::I32]);
        assert!(matches!(code[1], W::LocalTee(0)));
        assert!(matches!(code[4], W::LocalGet(0)));
        assert_eq!(entry, 1);
        assert_eq!(loops, [4]);
        assert_eq!(lines, [(0, 8), (1, 10), (4, 11)]);
    }

    #[test]
    fn only_disjoint_initialized_ranges_reuse_slots() {
        let mut locals = Locals {
            indices: Default::default(),
            extra: vec![ValType::I32; 6],
            params: 1,
        };
        let mut code = [
            W::LocalGet(0),
            W::LocalSet(1),
            W::LocalGet(1),
            W::LocalSet(2),
            W::LocalGet(2),
            W::LocalTee(3),
            W::LocalSet(4),
            W::Block(BlockType::Empty),
            W::LocalGet(5),
            W::Drop,
            W::End,
            W::LocalGet(4),
            W::LocalSet(6),
        ];
        compact(&mut locals, &mut code);
        assert_eq!(locals.extra.len(), 3);
        assert!(matches!(code[3], W::LocalSet(1)));
        assert!(matches!(code[4], W::LocalGet(1)));
        assert!(matches!(code[5], W::Nop));
        assert!(matches!(code[6], W::LocalSet(2)));
        assert!(matches!(code[8], W::LocalGet(3)));
        assert!(matches!(code[11], W::LocalGet(2)));
        assert!(matches!(code[12], W::Drop));
    }
}

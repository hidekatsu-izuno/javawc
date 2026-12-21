//! Share type construction instructions, never the resulting Java objects.

use std::{borrow::Cow, collections::HashMap};

use wasm_encoder::Encode;

use super::{BlockType, Code, W};

pub(super) fn shared<'a>(
    rows: impl Iterator<Item = (&'a (u32, u32), &'a Code)> + Clone,
) -> Option<Code> {
    let (&(first, _), _) = rows.clone().next()?;
    let (&(last, _), _) = rows.clone().last()?;
    let entries = rows.clone().count();
    let span = last.checked_sub(first)?.checked_add(1)? as usize;
    if entries < 4 || span > entries * 2 {
        #[cfg(test)]
        if crate::wasm::bytecode::link::size_profile::baseline() {
            return None;
        }
        return sparse(rows, entries);
    }

    let mut recipes = Vec::new();
    let mut selectors = HashMap::new();
    let mut targets = vec![u32::MAX; span];
    for (&(id, index), instructions) in rows {
        debug_assert_eq!(index, 0);
        let mut bytes = Vec::new();
        instructions.as_slice().encode(&mut bytes);
        let selector = *selectors.entry(bytes).or_insert_with(|| {
            let selector = recipes.len() as u32;
            recipes.push(instructions);
            selector
        });
        targets[(id - first) as usize] = selector;
    }

    let fallback = recipes.len() as u32;
    for target in &mut targets {
        if *target == u32::MAX {
            *target = fallback;
        }
    }
    let mut code = Vec::new();
    code.extend(std::iter::repeat_n(
        W::Block(BlockType::Empty),
        recipes.len() + 1,
    ));
    code.extend([
        W::LocalGet(0),
        W::I32Const(first as i32),
        W::I32Sub,
        W::BrTable(Cow::Owned(targets), fallback),
    ]);
    for recipe in recipes {
        code.push(W::End);
        code.extend(recipe.iter().cloned());
        code.push(W::Return);
    }
    code.push(W::End);
    Some(code)
}

// Sparse columns must not allocate a jump table proportional to the ID range.
// Group matching IDs in first-seen order. A taken branch skips directly to
// construction; a miss on the last ID skips the whole group.
fn sparse<'a>(
    rows: impl Iterator<Item = (&'a (u32, u32), &'a Code)>,
    entries: usize,
) -> Option<Code> {
    if entries < 2 {
        return None;
    }
    let mut groups: Vec<(&Code, Vec<u32>)> = Vec::new();
    let mut selectors = HashMap::new();
    for (&(id, index), value) in rows {
        debug_assert_eq!(index, 0);
        let mut bytes = Vec::new();
        value.as_slice().encode(&mut bytes);
        let slot = *selectors.entry(bytes).or_insert_with(|| {
            groups.push((value, Vec::new()));
            groups.len() - 1
        });
        groups[slot].1.push(id);
    }
    if groups.len() == entries {
        return None;
    }
    let mut code = Vec::new();
    for (value, ids) in groups {
        let mut runs = ids.chunk_by(|a, b| a.checked_add(1) == Some(*b));
        let last = runs.next_back().unwrap();
        if last.len() == ids.len() {
            test_run(&mut code, last, true);
            code.push(W::If(BlockType::Empty));
        } else {
            code.extend([W::Block(BlockType::Empty), W::Block(BlockType::Empty)]);
            for run in runs {
                test_run(&mut code, run, true);
                code.push(W::BrIf(0));
            }
            test_run(&mut code, last, false);
            code.extend([W::BrIf(1), W::End]);
        }
        code.extend(value.iter().cloned());
        code.extend([W::Return, W::End]);
    }
    Some(code)
}

// Only consecutive members with the same construction reach this test.
// Unsigned subtraction also rejects IDs below the start of the run.
fn test_run(code: &mut Code, ids: &[u32], inside: bool) {
    code.extend([W::LocalGet(0), W::I32Const(ids[0] as i32)]);
    if ids.len() == 1 {
        code.push(if inside { W::I32Eq } else { W::I32Ne });
    } else {
        code.extend([
            W::I32Sub,
            W::I32Const((ids.len() - 1) as i32),
            if inside { W::I32LeU } else { W::I32GtU },
        ]);
    }
}

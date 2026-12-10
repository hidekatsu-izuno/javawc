//! Dense metadata pages can share reification code between equal rows.

use std::{borrow::Cow, collections::HashMap};

use wasm_encoder::Encode;

use super::{BlockType, Code, W};

pub(super) fn dense<'a>(
    rows: impl Iterator<Item = (&'a (u32, u32), &'a Code)> + Clone,
) -> Option<Code> {
    let (&(first, _), _) = rows.clone().next()?;
    let (&(last, _), _) = rows.clone().last()?;
    let entries = rows.clone().count();
    let span = last.checked_sub(first)?.checked_add(1)? as usize;
    if entries < 4 || span > entries * 2 {
        return None;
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

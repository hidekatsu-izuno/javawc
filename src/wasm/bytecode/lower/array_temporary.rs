//! Eliminate temporary arrays without moving length evaluation, resolution
//! or the negative-size check. Large allocations keep their original path.
use super::*;

// Bound the maximum omitted payload to 64 KiB even for long and double.
const LIMIT: i32 = 8192;

pub(super) fn length(start: usize, code: &mut Instructions) {
    let W::ArrayNewDefault(class) = code[start] else {
        return;
    };
    let Some(producer) = start.checked_sub(1) else {
        return;
    };
    match code[producer] {
        W::I32Const(0..=LIMIT) => code[start..].fill(W::Nop),
        W::LocalGet(length) => {
            // new_array saved the checked length in an integer local.
            code[start..].fill(W::Nop);
            code.extend([
                W::I32Const(LIMIT),
                W::I32GtU,
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(length),
                W::ArrayNewDefault(class),
                W::ArrayLen,
                W::Else,
                W::LocalGet(length),
                W::End,
            ]);
        }
        _ => {}
    }
}

pub(super) fn element(
    start: usize,
    index: i32,
    kind: Value,
    code: &mut Instructions,
    lines: &mut [(usize, i32)],
) {
    let Some(producer) = start.checked_sub(1) else {
        return;
    };
    if !(0..LIMIT).contains(&index) || !matches!(code[start], W::ArrayNewDefault(_)) {
        return;
    }
    let value = match kind {
        Value::Int => W::I32Const(0),
        Value::Long => W::I64Const(0),
        Value::Float => W::F32Const(0.0f32.into()),
        Value::Double => W::F64Const(0.0f64.into()),
        Value::Ref(_) => W::RefNull(NULL_REF),
        _ => return,
    };
    match code[producer] {
        W::I32Const(length @ 1..=LIMIT) if index < length => {
            code[start..].fill(W::Nop);
            code[start] = W::Drop;
            *code.last_mut().unwrap() = value;
        }
        W::LocalGet(length) => {
            // The checked length is on the stack. An unsigned comparison
            // tests index < length <= LIMIT, including the zero-length case.
            // Retain the original allocation and access on failure so the
            // Java bounds exception and its message are generated as usual.
            let guard = [
                W::I32Const(index + 1),
                W::I32Sub,
                W::I32Const(LIMIT - index),
                W::I32LtU,
                W::If(BlockType::Result(kind.wasm())),
                value,
                W::Else,
                W::LocalGet(length),
            ];
            // A multiline expression can have its own index/access lines.
            for (pos, _) in lines.iter_mut().rev().take_while(|(pos, _)| *pos > start) {
                *pos += guard.len();
            }
            code.splice(start..start, guard);
            code.push(W::End);
        }
        _ => {}
    }
}

// Constant-index scratch arrays. Never allocate a local for a position
// that is only read, or observe the previous iteration's default value.
type Insn = (usize, Op);

pub(super) fn track(block: &[Insn]) -> bool {
    use crate::java::classfile::Number;
    let mut found = false;
    for (i, (_, op)) in block.iter().enumerate() {
        if matches!(op, Op::NewArray(_) | Op::NewReferenceArray { .. }) {
            // Dynamic one-use arrays can insert instructions before a
            // previous offset. Only collect stable instruction boundaries.
            if i == 0 || !matches!(block[i - 1].1, Op::Constant(Number::Int(0..))) {
                return false;
            }
            found |= matches!(op, Op::NewArray(_))
                && matches!(block.get(i + 1), Some((_, Op::Store(Value::Ref(_), _))));
        }
    }
    found
}

pub(super) fn replace(
    ops: &[Insn],
    start: usize,
    offsets: &[usize],
    locals: &mut Locals,
    code: &mut [W<'static>],
    analysis: &mut lifetime::Analysis,
) {
    let end = start + offsets.len() - 1;
    for (i, window) in ops[start..end].windows(3).enumerate() {
        let [
            (_, Op::Constant(crate::java::classfile::Number::Int(length @ 1..=LIMIT))),
            (_, Op::NewArray(desc)),
            (_, Op::Store(Value::Ref(_), slot)),
        ] = window
        else {
            continue;
        };
        let Some(element) = desc.strip_prefix('[') else {
            continue;
        };
        let edits = match uses(ops, start + i + 2, end, *slot, *length, &offsets[i..], code) {
            Ok(edits) => edits,
            Err(reason) => {
                if let Some(site) = analysis.get(ops[start + i + 1].0)
                    && site.decision == "wasm_gc"
                {
                    site.reason = Some(reason);
                }
                continue;
            }
        };
        let ty = match element {
            "B" | "C" | "S" | "Z" | "I" => ValType::I32,
            "J" => ValType::I64,
            "F" => ValType::F32,
            "D" => ValType::F64,
            _ => continue,
        };
        if let Some(site) = analysis.get(ops[start + i + 1].0) {
            let last = edits.last().unwrap().1;
            site.scalar("scalar_array", ops[start + i + last].0);
            site.indices.extend(edits.iter().map(|edit| edit.2));
        }
        let mut slots = BTreeMap::new();
        code[offsets[i]..offsets[i + 3]].fill(W::Nop);
        for (load, access, index, write) in edits {
            let site = &mut code[offsets[i + access]..offsets[i + access + 1]];
            site.fill(W::Nop);
            if write {
                let local = *slots.entry(index).or_insert_with(|| {
                    let local = locals.params + locals.extra.len() as u32;
                    locals.extra.push(ty);
                    local
                });
                for (dest, op) in site
                    .iter_mut()
                    .zip(narrow(element).chain([W::LocalSet(local)]))
                {
                    *dest = op;
                }
            } else {
                site[0] = match slots.get(&index) {
                    Some(&local) => W::LocalGet(local),
                    None => match ty {
                        ValType::I64 => W::I64Const(0),
                        ValType::F32 => W::F32Const(0f32.into()),
                        ValType::F64 => W::F64Const(0f64.into()),
                        _ => W::I32Const(0),
                    },
                };
            }
            code[offsets[i + load]..offsets[i + load + 2]].fill(W::Nop);
        }
    }
}

// Each edit records the receiver, access instruction, index and direction.
// Collect all of them before changing code. A single escaping alias,
// variable index, cross-block read or failing check keeps the entire array.
fn uses(
    ops: &[Insn],
    store: usize,
    end: usize,
    slot: u16,
    length: i32,
    offsets: &[usize],
    code: &[W<'static>],
) -> std::result::Result<Vec<(usize, usize, i32, bool)>, &'static str> {
    let at = |i: usize| &code[offsets[i]..offsets[i + 1]];
    if !matches!(at(0), [W::I32Const(n)] if *n == length)
        || !matches!(at(1), [W::ArrayNewDefault(_)])
        || !matches!(at(2), [W::LocalSet(_)])
    {
        return Err("allocation requires additional instructions");
    }
    let mut edits = Vec::new();
    for (pos, (_, op)) in ops.iter().enumerate() {
        match op {
            Op::Store(_, id) if *id == slot && pos != store => return Err("array slot reused"),
            Op::Load(Value::Ref(_), id) if *id == slot => {}
            _ => continue,
        }
        if pos <= store || pos + 2 >= end {
            return Err("array use outside the straight-line region");
        }
        if edits.len() >= 64 {
            return Err("array access limit exceeded");
        }
        let load = pos - store + 2;
        let [W::I32Const(index)] = at(load + 1) else {
            return Err("nonconstant index or escaping array");
        };
        if !(0..length).contains(index) {
            return Err("index outside array bounds");
        }
        if !matches!(at(load), [W::LocalGet(_)])
            || !matches!(
                ops[pos + 1].1,
                Op::Constant(crate::java::classfile::Number::Int(_))
            )
        {
            return Err("array or index computation not isolated");
        }
        let mut cursor = pos + 2;
        // The first literal could be just the start of an expression
        // such as a[1 + i]. Prove the value expression never consumes it.
        let mut depth = 0usize;
        while cursor < end {
            match ops[cursor].1 {
                Op::Constant(_)
                | Op::Load(Value::Int | Value::Long | Value::Float | Value::Double, _) => {
                    depth += 1
                }
                Op::Numeric { right, .. } => {
                    depth = depth
                        .checked_sub(1 + usize::from(right.is_some()))
                        .ok_or("computed array index")?
                        + 1;
                }
                _ => break,
            }
            cursor += 1;
        }
        if cursor == end {
            return Err("no matching access in the block");
        }
        let Op::ArrayAccess {
            element: Element::Primitive(_),
            write,
        } = ops[cursor].1
        else {
            return Err("array escapes or value expression not supported");
        };
        let access = cursor - store + 2;
        if depth != usize::from(write) || at(access).len() < 3 {
            return Err("array access not isolated");
        }
        edits.push((load, access, *index, write));
    }
    (edits.len() >= 2)
        .then_some(edits)
        .ok_or("fewer than two local accesses")
}

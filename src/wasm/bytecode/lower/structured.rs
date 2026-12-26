//! Structured WebAssembly control flow for reducible Java bytecode methods.
//!
//! Replaces the flat `loop { br_table($pc) }` dispatch state machine with
//! nested Wasm `loop` / `block` / `br` / `br_if` instructions when the CFG
//! has contiguous, single-entry, properly nested natural loops.

use std::collections::{BTreeMap, VecDeque};

use wasm_encoder::{BlockType, Instruction as W};

use super::Op;

pub(super) struct Plan {
    /// For each loop header block `h`, `loop_tail[h] = Some(tail)`.
    loop_tail: Vec<Option<usize>>,
    /// Blocks directly owned by root (`None`), in descending order.
    root_blocks: Vec<usize>,
    /// For each loop header `h`, blocks directly owned by loop `h`, in descending order.
    loop_blocks: Vec<Vec<usize>>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct HoistedArray {
    pub heap: u32,
    pub ref_local: u32,
    pub len_local: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Scope {
    Block { target: usize },
    Loop { header: usize, tail: usize },
}

pub(super) struct Emitter {
    plan: Plan,
    scope: Vec<Scope>,
}

impl Plan {
    pub(super) fn analyze(
        instructions: &[(usize, Op)],
        starts: &[usize],
        leaders: &[usize],
        labels: &BTreeMap<usize, u32>,
    ) -> Option<Self> {
        let n = starts.len();
        if n <= 1 {
            return None;
        }
        // Build successor and predecessor lists over basic block indices 0..n.
        let mut succs = vec![Vec::<usize>::new(); n];
        let mut preds = vec![Vec::<usize>::new(); n];
        for block in 0..n {
            let start = starts[block];
            let end = starts.get(block + 1).copied().unwrap_or(instructions.len());
            if start >= end {
                return None;
            }
            let (_, last) = &instructions[end - 1];
            if matches!(last, Op::Switch(_)) {
                return None;
            }
            let mut add_edge = |to_offset: usize| -> Option<()> {
                let target = *labels.get(&to_offset)? as usize;
                if !succs[block].contains(&target) {
                    succs[block].push(target);
                    preds[target].push(block);
                }
                Some(())
            };
            for target in last.targets() {
                add_edge(target)?;
            }
            let falls_through = !matches!(
                last,
                Op::Jump(_)
                    | Op::Return(_)
                    | Op::Throw
                    | Op::Switch(_)
                    | Op::EnterSubroutine { .. }
                    | Op::Jsr { .. }
                    | Op::Ret(_)
            );
            if falls_through {
                if block + 1 >= n {
                    return None;
                }
                add_edge(leaders[block + 1])?;
            }
        }

        // Verify all blocks 0..n are reachable from block 0.
        let mut reachable = vec![false; n];
        let mut queue = VecDeque::new();
        reachable[0] = true;
        queue.push_back(0);
        while let Some(u) = queue.pop_front() {
            for &v in &succs[u] {
                if !reachable[v] {
                    reachable[v] = true;
                    queue.push_back(v);
                }
            }
        }
        if reachable.iter().any(|&r| !r) {
            return None;
        }

        // Identify natural loops from backward edges u -> h (h <= u).
        let mut loop_tail = vec![None; n];
        let mut intervals = Vec::<(usize, usize)>::new();
        for h in 0..n {
            let back_preds: Vec<usize> = preds[h].iter().copied().filter(|&p| p >= h).collect();
            if back_preds.is_empty() {
                continue;
            }
            let mut in_loop = vec![false; n];
            in_loop[h] = true;
            let mut work = VecDeque::new();
            let mut max_block = h;
            for p in back_preds {
                if !in_loop[p] {
                    in_loop[p] = true;
                    max_block = max_block.max(p);
                    work.push_back(p);
                }
            }
            while let Some(b) = work.pop_front() {
                for &p in &preds[b] {
                    if p < h {
                        // Irreducible / non-contiguous entry before header.
                        return None;
                    }
                    if !in_loop[p] {
                        in_loop[p] = true;
                        max_block = max_block.max(p);
                        work.push_back(p);
                    }
                }
            }
            // Enforce single-entry contiguity for every block in (h+1)..=max_block.
            for b in (h + 1)..=max_block {
                for &p in &preds[b] {
                    if p < h || p > max_block {
                        return None;
                    }
                }
            }
            loop_tail[h] = Some(max_block);
            intervals.push((h, max_block));
        }

        // Verify all loop intervals are either disjoint or strictly nested.
        for i in 0..intervals.len() {
            let (_, t1) = intervals[i];
            for &(h2, t2) in &intervals[i + 1..] {
                // Since h1 < h2, they overlap improperly iff h2 <= t1 && t1 < t2.
                if h2 <= t1 && t1 < t2 {
                    return None;
                }
            }
        }

        // Assign each block k > 0 to its innermost enclosing loop (h < k <= t), or root.
        let mut root_blocks = Vec::new();
        let mut loop_blocks = vec![Vec::new(); n];
        for k in 1..n {
            let mut owner: Option<usize> = None;
            for &(h, t) in &intervals {
                if h < k && k <= t {
                    owner = Some(h);
                }
            }
            match owner {
                None => root_blocks.push(k),
                Some(h) => loop_blocks[h].push(k),
            }
        }
        root_blocks.reverse();
        for blocks in &mut loop_blocks {
            blocks.reverse();
        }

        Some(Self {
            loop_tail,
            root_blocks,
            loop_blocks,
        })
    }

    pub(super) fn into_emitter(self) -> Emitter {
        Emitter {
            plan: self,
            scope: Vec::new(),
        }
    }
}

impl Emitter {
    pub(super) fn open_root(&mut self, code: &mut Vec<W<'static>>) {
        for &target in &self.plan.root_blocks {
            code.push(W::Block(BlockType::Empty));
            self.scope.push(Scope::Block { target });
        }
    }

    pub(super) fn loop_tail(&self, block: usize) -> Option<usize> {
        self.plan.loop_tail.get(block).copied().flatten()
    }

    pub(super) fn close_block_entry(&mut self, block: usize, code: &mut Vec<W<'static>>) {
        if block > 0 {
            let top = self.scope.pop();
            debug_assert_eq!(top, Some(Scope::Block { target: block }));
            code.push(W::End);
        }
    }

    pub(super) fn enter_loop_if_header(
        &mut self,
        block: usize,
        code: &mut Vec<W<'static>>,
        preheader: impl FnOnce(usize, &mut Vec<W<'static>>, &Self),
    ) {
        if let Some(tail) = self.plan.loop_tail[block] {
            preheader(tail, code, self);
            code.push(W::Loop(BlockType::Empty));
            self.scope.push(Scope::Loop {
                header: block,
                tail,
            });
            for &target in &self.plan.loop_blocks[block] {
                code.push(W::Block(BlockType::Empty));
                self.scope.push(Scope::Block { target });
            }
        }
    }

    pub(super) fn outer_depth(&self) -> u32 {
        self.scope.len() as u32
    }

    pub(super) fn depth(&self, block: usize, target: usize) -> u32 {
        let pos = if target > block {
            self.scope
                .iter()
                .rposition(|&s| s == Scope::Block { target })
                .expect("forward target block must be open")
        } else {
            self.scope
                .iter()
                .rposition(|&s| matches!(s, Scope::Loop { header, .. } if header == target))
                .expect("backward loop header must be open")
        };
        (self.scope.len() - 1 - pos) as u32
    }

    pub(super) fn close_loops_at(&mut self, block: usize, code: &mut Vec<W<'static>>) -> bool {
        let mut closed = false;
        while let Some(Scope::Loop { tail, .. }) = self.scope.last().copied() {
            if tail != block {
                break;
            }
            self.scope.pop();
            code.push(W::End);
            closed = true;
        }
        closed
    }

    pub(super) fn finish(self) {
        debug_assert!(self.scope.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Comparison;

    #[test]
    fn analyzes_nested_sieve_like_loops() {
        // Block 0 (off 0): i=2 -> fallthrough to 1
        // Block 1 (off 2): outer header: if (i*i > n) goto 5 else 2
        // Block 2 (off 6): inner init: j=i*i -> fallthrough to 3
        // Block 3 (off 8): inner header: if (j > n) goto 4 else fallthrough -> wait, inner body
        // Let's model 5 blocks:
        // 0: off 0 -> fallthrough 1
        // 1: off 2 (outer header): Branch(5) -> 2 or 5
        // 2: off 4 (inner header): Branch(4) -> 3 or 4
        // 3: off 6 (inner body): Jump(2)
        // 4: off 8 (outer latch): Jump(1)
        // 5: off 10 (exit): Return(None)
        let cmp = Comparison::Int {
            instruction: W::I32GtS,
            unary: false,
        };
        let instructions = vec![
            (0, Op::Nop),
            (2, Op::Branch { target: 10, comparison: cmp.clone() }),
            (4, Op::Branch { target: 8, comparison: cmp }),
            (6, Op::Jump(4)),
            (8, Op::Jump(2)),
            (10, Op::Return(None)),
        ];
        let starts = [0, 1, 2, 3, 4, 5];
        let leaders = [0, 2, 4, 6, 8, 10];
        let labels: BTreeMap<_, _> = leaders.iter().copied().zip(0u32..).collect();
        let plan = Plan::analyze(&instructions, &starts, &leaders, &labels).unwrap();
        assert_eq!(plan.loop_tail[1], Some(4));
        assert_eq!(plan.loop_tail[2], Some(3));
        let mut emitter = plan.into_emitter();
        let mut code = Vec::new();
        emitter.open_root(&mut code);
        for b in 0..6 {
            emitter.close_block_entry(b, &mut code);
            emitter.enter_loop_if_header(b, &mut code, |_, _, _| {});
            match b {
                1 => {
                    let d = emitter.depth(1, 5);
                    code.push(W::BrIf(d));
                }
                2 => {
                    let d = emitter.depth(2, 4);
                    code.push(W::BrIf(d));
                }
                3 => {
                    let d = emitter.depth(3, 2);
                    assert_eq!(d, 0);
                    code.push(W::Br(d));
                }
                4 => {
                    let d = emitter.depth(4, 1);
                    assert_eq!(d, 0);
                    code.push(W::Br(d));
                }
                5 => code.push(W::Return),
                _ => {}
            }
            emitter.close_loops_at(b, &mut code);
        }
        emitter.finish();
    }
}

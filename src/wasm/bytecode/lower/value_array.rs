//! Private arrays whose elements can be represented by values or argument indices.
//! Verify Java bytecode normally. Commit a complete set of edits only after
//! linking has proved every factory and consumer to be a direct built-in.
mod enums;
mod iterator_step;

use super::super::boxing::Primitive;
use super::*;
use crate::java::classfile::Number;
use std::ops::Range;

type Insn = (usize, Op);

pub(super) struct Plan {
    steps: Vec<iterator_step::Step>,
    arrays: Vec<Candidate>,
    tables: Vec<enums::Table>,
    spans: Vec<Range<usize>>,
}

struct Candidate {
    allocation: usize,
    slot: u16,
    primitive: Primitive,
    string: bool,
    accesses: Vec<Access>,
}

enum Access {
    Write {
        at: usize,
        clear: bool,
    },
    Read {
        at: usize,
        test: bool,
        at_zero: bool,
    },
}

struct Edit(Range<usize>, Instructions);

impl Plan {
    pub(super) fn analyze<R: Read + Seek>(
        ops: &[Insn],
        starts: &[usize],
        signature: &Signature,
        link: &Linker<R>,
    ) -> Option<Self> {
        if ops.len() > 2048 {
            return None;
        }
        let params: usize = signature.params.iter().map(|v| v.slots()).sum();
        let mut arrays = Vec::new();
        let mut tables = Vec::new();
        let mut examined = 0;
        for (i, pair) in ops.windows(2).enumerate() {
            let [
                (_, Op::NewReferenceArray { component, .. }),
                (_, Op::Store(Value::Ref(_), slot)),
            ] = pair
            else {
                continue;
            };
            if usize::from(*slot) < params || starts.binary_search(&(i + 1)).is_ok() {
                continue;
            }
            examined += 1;
            if examined > 16 {
                break;
            }
            let string = component == "java/lang/String";
            let primitive = if string {
                Primitive::Char
            } else {
                let Some(kind) = Primitive::by_wrapper(component) else {
                    if let Some(table) =
                        enums::Table::analyze(ops, starts, i, *slot, component, signature, link)
                    {
                        tables.push(table);
                    }
                    continue;
                };
                if kind == Primitive::Void {
                    continue;
                }
                kind
            };
            if let Some(accesses) = uses(ops, starts, i, *slot) {
                arrays.push(Candidate {
                    allocation: i,
                    slot: *slot,
                    primitive,
                    string,
                    accesses,
                });
            }
        }
        let steps = if link.classes.shared_builtin_state() {
            iterator_step::analyze(ops)
        } else {
            Vec::new()
        };
        if arrays.is_empty() && tables.is_empty() && steps.is_empty() {
            return None;
        }
        Some(Self {
            steps,
            arrays,
            tables,
            spans: vec![0..0; ops.len()],
        })
    }

    pub(super) fn record(&mut self, i: usize, span: Range<usize>) {
        self.spans[i] = span;
    }

    pub(super) fn apply<R: Read + Seek>(
        self,
        link: &mut Linker<R>,
        locals: &mut Locals,
        code: &mut Instructions,
        lines: &mut [(usize, i32)],
        loops: &mut [usize],
        mut report: impl FnMut(usize, &'static str),
    ) -> Result<()> {
        let mut edits = Vec::new();
        let mut applied = Vec::new();
        for candidate in self.arrays {
            if candidate.valid(&self.spans, code, link) {
                let inline = candidate.emit(&self.spans, code, link, locals, &mut edits)?;
                let reason = if inline {
                    "primitive array with local presence mask"
                } else {
                    "primitive array with presence bitmap"
                };
                applied.push((candidate.allocation, reason));
            }
        }
        for table in self.tables {
            if let Some(index) = table.emit(&self.spans, code, link, locals, &mut edits)? {
                applied.push((index, "byte array of enum argument indices"));
            }
        }
        for step in self.steps {
            step.emit(&self.spans, code, link, locals, &mut edits);
        }
        if edits.is_empty() {
            return Ok(());
        }
        edits.sort_unstable_by_key(|e| e.0.start);
        // Source locations and scheduler ticks refer to the original op starts.
        let mut positions = vec![0; code.len() + 1];
        let mut new = Vec::with_capacity(code.len());
        let mut cursor = 0;
        for Edit(span, replacement) in edits {
            if span.start < cursor {
                return Ok(());
            }
            positions[cursor..span.start]
                .iter_mut()
                .enumerate()
                .for_each(|(i, p)| *p = new.len() + i);
            new.extend_from_slice(&code[cursor..span.start]);
            positions[span.clone()].fill(new.len());
            new.extend(replacement);
            cursor = span.end;
        }
        for (i, p) in positions[cursor..].iter_mut().enumerate() {
            *p = new.len() + i;
        }
        new.extend_from_slice(&code[cursor..]);
        for pos in lines.iter_mut().map(|(pos, _)| pos).chain(loops) {
            *pos = positions[*pos];
        }
        *code = new;
        for (index, reason) in applied {
            report(index, reason);
        }
        Ok(())
    }
}

// A unique astore to a non-parameter local dominates every verified aload.
// Each use must consume the array before another basic block can enter.
fn uses(ops: &[Insn], starts: &[usize], allocation: usize, slot: u16) -> Option<Vec<Access>> {
    use Op::*;
    let mut accesses = Vec::new();
    let mut stored = false;
    let mut read = false;
    for (i, (_, op)) in ops.iter().enumerate() {
        match op {
            Store(Value::Ref(_), dest) if *dest == slot && i != allocation + 1 => return None,
            Load(Value::Ref(_), src) if *src == slot => {}
            _ => continue,
        }
        let end = starts
            .get(starts.partition_point(|&s| s <= i))
            .copied()
            .unwrap_or(ops.len());
        let tail = &ops[i + 1..end];
        if matches!(tail.first()?.1, ArrayLength) {
            continue;
        }
        if !matches!(tail[0].1, Load(Value::Int, _) | Constant(Number::Int(_))) {
            return None;
        }
        let at = i + 2;
        match &tail.get(1)?.1 {
            ArrayAccess {
                element: Element::Reference,
                write: false,
            } => {
                let at_zero = matches!(tail.get(2)?.1, Constant(Number::Int(0)));
                let test = match &tail.get(2 + usize::from(at_zero))?.1 {
                    Call {
                        kind: CallKind::Virtual,
                        interface: false,
                        ..
                    } => false,
                    Branch {
                        comparison: Comparison::Reference { unary: true, .. },
                        ..
                    } if !at_zero => true,
                    _ => return None,
                };
                accesses.push(Access::Read { at, test, at_zero });
                read = true;
            }
            Null if matches!(
                tail.get(2)?.1,
                ArrayAccess {
                    element: Element::Reference,
                    write: true
                }
            ) =>
            {
                accesses.push(Access::Write {
                    at: at + 1,
                    clear: true,
                })
            }
            _ => {
                // Evaluate a self-contained numeric expression above array,index.
                // No dup, stack shuffles, reference operands or side exits.
                let mut depth = 0usize;
                let mut j = 1;
                loop {
                    match &tail.get(j)?.1 {
                        Load(Value::Int | Value::Long | Value::Float | Value::Double, _)
                        | Constant(_) => depth += 1,
                        Numeric { right, .. } if depth > usize::from(right.is_some()) => {
                            depth -= usize::from(right.is_some())
                        }
                        Call {
                            kind: CallKind::Static,
                            interface: false,
                            ..
                        } if depth == 1 => break,
                        _ => return None,
                    }
                    j += 1;
                }
                if !matches!(
                    tail.get(j + 1)?.1,
                    ArrayAccess {
                        element: Element::Reference,
                        write: true
                    }
                ) {
                    return None;
                }
                accesses.push(Access::Write {
                    at: i + j + 2,
                    clear: false,
                });
                stored = true;
            }
        }
    }
    (stored && read).then_some(accesses)
}

impl Candidate {
    fn valid<R: Read + Seek>(
        &self,
        spans: &[Range<usize>],
        code: &[W<'static>],
        link: &Linker<R>,
    ) -> bool {
        let ops = |i: usize| &code[spans[i].clone()];
        if !matches!(ops(self.allocation), [.., W::ArrayNewDefault(_)])
            || !matches!(ops(self.allocation + 1), [W::LocalSet(_)])
        {
            return false;
        }
        self.accesses.iter().all(|access| match *access {
            Access::Write { at, clear } => {
                if !matches!(ops(at), [.., W::ArraySet(_)]) {
                    return false;
                }
                if clear {
                    return matches!(ops(at - 1), [W::RefNull(_)]);
                }
                let [W::Call(id)] = ops(at - 1) else {
                    return false;
                };
                match link.temporary_result(*id) {
                    Some(Temporary::Boxed(kind)) => !self.string && kind == self.primitive,
                    Some(Temporary::CharacterString) => self.string,
                    _ => false,
                }
            }
            Access::Read { at, test, at_zero } => {
                if !matches!(ops(at), [.., W::ArrayGet(_)]) {
                    return false;
                }
                if test {
                    return matches!(ops(at + 1), [W::RefIsNull, ..]);
                }
                if at_zero && !matches!(ops(at + 1), [W::I32Const(0)]) {
                    return false;
                }
                let [.., W::Call(id)] = ops(at + 1 + usize::from(at_zero)) else {
                    return false;
                };
                link.value_array_read(*id, self.primitive, self.string, at_zero)
                    .is_some()
            }
        })
    }

    fn emit<R: Read + Seek>(
        &self,
        spans: &[Range<usize>],
        code: &[W<'static>],
        link: &mut Linker<R>,
        locals: &mut Locals,
        edits: &mut Vec<Edit>,
    ) -> Result<bool> {
        let desc = self.primitive.descriptor();
        let component = Component::Primitive(desc.as_bytes()[0]);
        let heap = link.classes.load(&format!("[{desc}"))?;
        let words = link.classes.load("[I")?;
        let array = locals.index(Location::Temporary(0), Value::Ref(OBJECT));
        let index = locals.index(Location::Temporary(1), Value::Int);
        let value = locals.index(Location::Temporary(2), component.kind());
        let end = spans[self.allocation].end;
        let inline = matches!(code[..end - 1].last(), Some(W::I32Const(0..=32)));
        let bits = locals.index(
            Location::Presence(self.slot),
            if inline {
                Value::Int
            } else {
                Value::Ref(OBJECT)
            },
        );
        let bounds = link.exception(Builtin::ArrayIndexOutOfBoundsException);
        let cast = |ty| W::RefCastNonNull(HeapType::Concrete(ty));
        let word = || {
            [
                W::LocalGet(bits),
                cast(words),
                W::LocalGet(index),
                W::I32Const(5),
                W::I32ShrU,
            ]
        };
        let read_word = |out: &mut Instructions| {
            if inline {
                out.push(W::LocalGet(bits));
            } else {
                out.extend(word());
                out.push(W::ArrayGet(words));
            }
            out.extend([W::I32Const(1), W::LocalGet(index), W::I32Shl]);
        };
        let allocation = if inline {
            // Clear the register on every allocation, including loop back edges.
            vec![W::ArrayNewDefault(heap), W::I32Const(0), W::LocalSet(bits)]
        } else {
            // +31 cannot overflow unsigned i32 for a non-negative Java length.
            vec![
                W::LocalTee(index),
                W::ArrayNewDefault(heap),
                W::LocalGet(index),
                W::I32Const(31),
                W::I32Add,
                W::I32Const(5),
                W::I32ShrU,
                W::ArrayNewDefault(words),
                W::LocalSet(bits),
            ]
        };
        edits.push(Edit(end - 1..end, allocation));
        for access in &self.accesses {
            let mut out = vec![];
            let at = match *access {
                Access::Write { at, clear } => {
                    edits.push(Edit(spans[at - 1].clone(), vec![]));
                    if !clear {
                        if self.primitive == Primitive::Boolean {
                            out.extend(narrow("Z"));
                        }
                        out.push(W::LocalSet(value));
                    }
                    at
                }
                Access::Read { at, .. } => at,
            };
            out.extend([W::LocalSet(index), W::LocalSet(array)]);
            arrays::check_index(array, index, bounds, &mut out);
            match *access {
                Access::Write { clear, .. } => {
                    if !clear {
                        out.extend([
                            W::LocalGet(array),
                            cast(heap),
                            W::LocalGet(index),
                            W::LocalGet(value),
                            W::ArraySet(heap),
                        ]);
                    }
                    if !inline {
                        out.extend(word());
                    }
                    read_word(&mut out);
                    if clear {
                        out.extend([W::I32Const(-1), W::I32Xor, W::I32And]);
                    } else {
                        out.push(W::I32Or);
                    }
                    out.push(if inline {
                        W::LocalSet(bits)
                    } else {
                        W::ArraySet(words)
                    });
                }
                Access::Read { test, at_zero, .. } => {
                    read_word(&mut out);
                    out.push(W::I32And);
                    let next = spans[at + 1].start;
                    if test {
                        edits.push(Edit(next..next + 1, vec![W::I32Eqz]));
                    } else {
                        let end = spans[at + 1 + usize::from(at_zero)].end;
                        let W::Call(id) = code[end - 1] else {
                            unreachable!()
                        };
                        let length = link
                            .value_array_read(id, self.primitive, self.string, at_zero)
                            .unwrap();
                        let mut read = vec![W::If(BlockType::Result(component.kind().wasm()))];
                        if length {
                            read.push(W::I32Const(1));
                        } else {
                            read.extend([
                                W::LocalGet(array),
                                cast(heap),
                                W::LocalGet(index),
                                component.get(heap),
                            ]);
                        }
                        // Replay the original null path, including helpful NPE
                        // text and the source line of the Java invocation.
                        read.extend([W::Else, W::RefNull(NULL_REF)]);
                        read.extend_from_slice(&code[next..end]);
                        read.push(W::End);
                        edits.push(Edit(next..end, read));
                    }
                }
            }
            edits.push(Edit(spans[at].clone(), out));
        }
        Ok(inline)
    }
}

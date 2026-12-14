//! Index immutable enum arguments rather than reconstructing constants from
//! ordinals. The same argument may be null or alias another argument.
use super::*;
use crate::java::classfile::ENUM;

pub(super) struct Table {
    allocation: usize,
    class: u32,
    sources: Vec<u16>,
    writes: Vec<(usize, usize)>,
    reads: Vec<usize>,
}

impl Table {
    pub(super) fn analyze<R: Read + Seek>(
        ops: &[Insn],
        starts: &[usize],
        allocation: usize,
        slot: u16,
        component: &str,
        signature: &Signature,
        link: &Linker<R>,
    ) -> Option<Self> {
        use Op::*;
        let class = link.classes.loaded(component)?;
        if link.classes.access(class) & ENUM == 0 || link.classes.defined_identity(class).is_some()
        {
            return None;
        }
        let mut table = Self {
            allocation,
            class,
            sources: Vec::new(),
            writes: Vec::new(),
            reads: Vec::new(),
        };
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
            if matches!(
                tail.get(1)?.1,
                ArrayAccess {
                    element: Element::Reference,
                    write: false
                }
            ) {
                table.reads.push(i + 2);
                continue;
            }
            if !matches!(
                tail.get(2)?.1,
                ArrayAccess {
                    element: Element::Reference,
                    write: true
                }
            ) {
                return None;
            }
            let tag =
                match tail[1].1 {
                    Null => 0,
                    Load(Value::Ref(_), source) => {
                        if let Some(k) = table.sources.iter().position(|&s| s == source) {
                            k + 1
                        } else {
                            // Bound the select chain. Require the exact descriptor
                            // so stores can never throw ArrayStoreException.
                            if table.sources.len() == 3 {
                                return None;
                            }
                            let mut pos = 0;
                            let ty = signature.params.iter().find(|kind| {
                                let here = pos;
                                pos += kind.slots();
                                here == usize::from(source)
                            })?;
                            if *ty!=Value::Ref(class) || ops.iter().any(|(_,op)|
                            matches!(op,Store(Value::Ref(_),dest) if *dest==source)) {return None;}
                            table.sources.push(source);
                            table.sources.len()
                        }
                    }
                    _ => return None,
                };
            table.writes.push((i + 3, tag));
        }
        (!table.sources.is_empty() && !table.reads.is_empty()).then_some(table)
    }

    pub(super) fn emit<R: Read + Seek>(
        &self,
        spans: &[Range<usize>],
        code: &[W<'static>],
        link: &mut Linker<R>,
        locals: &mut Locals,
        edits: &mut Vec<Edit>,
    ) -> Result<Option<usize>> {
        let span = |i: usize| &code[spans[i].clone()];
        let [.., W::ArrayNewDefault(original)] = span(self.allocation) else {
            return Ok(None);
        };
        if link.classes.component(*original) != Some(Component::Reference(self.class))
            || !matches!(span(self.allocation + 1), [W::LocalSet(_)])
            || self
                .reads
                .iter()
                .any(|&i| !matches!(span(i), [.., W::ArrayGet(_)]))
            || self.writes.iter().any(|&(i, tag)| {
                !matches!(span(i), [.., W::ArraySet(_)])
                    || !matches!(
                        (tag, span(i - 1)),
                        (0, [W::RefNull(_)]) | (1.., [W::LocalGet(_)])
                    )
            })
        {
            return Ok(None);
        }
        let bytes = link.classes.load("[B")?;
        let array = locals.index(Location::Temporary(0), Value::Ref(OBJECT));
        let index = locals.index(Location::Temporary(1), Value::Int);
        let tag_slot = locals.index(Location::Temporary(2), Value::Int);
        let bounds = link.exception(Builtin::ArrayIndexOutOfBoundsException);
        let end = spans[self.allocation].end;
        edits.push(Edit(end - 1..end, vec![W::ArrayNewDefault(bytes)]));
        let address = || {
            let mut out = vec![W::LocalSet(index), W::LocalSet(array)];
            arrays::check_index(array, index, bounds, &mut out);
            out.extend([
                W::LocalGet(array),
                W::RefCastNonNull(HeapType::Concrete(bytes)),
                W::LocalGet(index),
            ]);
            out
        };
        for &(i, tag) in &self.writes {
            // A null argument resolves to null on every read as well.
            edits.push(Edit(spans[i - 1].clone(), vec![]));
            let mut store = address();
            store.extend([W::I32Const(tag as i32), W::ArraySet(bytes)]);
            edits.push(Edit(spans[i].clone(), store));
        }
        for &i in &self.reads {
            let mut read = address();
            read.extend([
                W::ArrayGetU(bytes),
                W::LocalSet(tag_slot),
                W::RefNull(NULL_REF),
            ]);
            for (k, &source) in self.sources.iter().enumerate() {
                let local = locals.index(Location::Java(source), Value::Ref(self.class));
                read.extend([
                    W::LocalGet(local),
                    W::LocalGet(tag_slot),
                    W::I32Const((k + 1) as i32),
                    W::I32Ne,
                    W::TypedSelect(exceptions::PAYLOAD),
                ]);
            }
            edits.push(Edit(spans[i].clone(), read));
        }
        Ok(Some(self.allocation))
    }
}

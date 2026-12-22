//! Each explicitly requested group sequence runs one validation pass per
//! step. A violation anywhere in the bean graph ends the sequence.
use super::cascade::FRAME;
use super::index::{RESULT, TEMP};
use super::*;
use crate::java::classfile::{AnnotationValue as A, ClassFile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Sequences(BTreeMap<String, Vec<String>>, BTreeMap<String, Vec<String>>);
impl Sequences {
    pub(super) fn has_sequences(&self) -> bool {
        !self.0.is_empty() || !self.1.is_empty()
    }

    pub(super) fn collect(&mut self, file: &ClassFile) -> Result<()> {
        for a in file.runtime_annotations(|d| d == "Ljakarta/validation/GroupSequence;")? {
            if let Some(A::Array(items)) = a.elements.get("value") {
                let names = items
                    .iter()
                    .filter_map(|v| {
                        let A::Class(d) = v else { return None };
                        Some(d.strip_prefix('L')?.strip_suffix(';')?.to_owned())
                    })
                    .collect();
                if file.access & INTERFACE == 0 {
                    self.1.insert(file.name.clone(), names);
                } else {
                    self.0.insert(file.name.clone(), names);
                }
            }
        }
        Ok(())
    }

    // Validate conversions at the declaration site, before reading the
    // bean. Container elements have independent conversion namespaces.
    pub(super) fn invalid_conversions(
        &self,
        direct: &[index::Rule],
        targets: &[container::TargetRules],
    ) -> bool {
        std::iter::once(direct)
            .chain(targets.iter().map(|target| target.constraints.as_slice()))
            .any(|rules| {
                let mut sources = BTreeSet::new();
                for rule in rules.iter().filter(|a| a.descriptor == index::CONVERT) {
                    let from = match rule.elements.get("from") {
                        None => index::DEFAULT_GROUP,
                        Some(A::Class(desc)) => desc
                            .strip_prefix('L')
                            .and_then(|s| s.strip_suffix(';'))
                            .unwrap_or(desc),
                        _ => return true,
                    };
                    if self.0.contains_key(from) || !sources.insert(from) {
                        return true;
                    }
                }
                !sources.is_empty() && !rules.iter().any(|a| a.descriptor == index::VALID)
            })
    }

    pub(super) fn defaults(&self, name: &str) -> Option<Vec<String>> {
        self.mapped_defaults(name, None)
    }

    pub(super) fn mapped_defaults(
        &self,
        name: &str,
        bean: Option<&index::mappings::Bound>,
    ) -> Option<Vec<String>> {
        let groups = match bean {
            Some(b) if b.sequence.is_some() => b.sequence.as_ref()?,
            Some(b) if b.ignore_class => return None,
            _ => self.1.get(name)?,
        };
        let mut order = Vec::new();
        let mut seen = BTreeSet::new();
        if !groups.iter().any(|n| n == name) || groups.iter().any(|n| n == index::DEFAULT_GROUP) {
            return Some(order);
        }
        let mut todo = groups.iter().rev().collect::<Vec<_>>();
        let mut done = BTreeSet::new();
        while let Some(group) = todo.pop() {
            if !seen.insert(group) {
                continue;
            }
            if group == name {
                order.push(index::DEFAULT_GROUP.to_owned());
            } else if let Some(children) = self.0.get(group) {
                if self.cyclic(group, &mut BTreeSet::new(), &mut done) {
                    return Some(Vec::new());
                }
                todo.extend(children.iter().rev());
            } else {
                order.push(group.clone());
            }
        }
        Some(order)
    }

    fn cyclic<'a>(
        &'a self,
        name: &'a str,
        path: &mut BTreeSet<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> bool {
        let Some(groups) = self.0.get(name) else {
            return false;
        };
        if done.contains(name) {
            return false;
        }
        if !path.insert(name) {
            return true;
        }
        if groups.iter().any(|group| self.cyclic(group, path, done)) {
            return true;
        }
        path.remove(name);
        done.insert(name);
        false
    }

    pub(super) fn emit<R: Read + Seek>(
        &self,
        executable: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let engine = l.builtin_instance(B(Engine));
        let (name, desc) = if executable {
            ("javawcInvoke", INVOKE_SCAN)
        } else {
            ("javawcCheck", SCAN)
        };
        let scan = virtual_call_from(engine, B(Engine), name, desc, l)?;
        let empty = virtual_call(J(C::Set), "isEmpty", "()Z", l)?;
        let array = l.classes.load("[Ljava/lang/Class;")?;
        c.extend([
            W::LocalGet(5),
            cast(array),
            W::ArrayLen,
            W::I32Const(1),
            W::I32GtU,
            W::If(EMPTY),
        ]);
        self.mixed(array, scan, l, c)?;
        c.extend([
            W::Else,
            W::LocalGet(5),
            cast(array),
            W::ArrayLen,
            W::If(EMPTY),
        ]);
        let merge = virtual_call(J(C::Set), "addAll", "(Ljava/util/Collection;)Z", l)?;
        c.push(W::Block(EMPTY));
        let mut done = BTreeSet::new();
        for (name, steps) in &self.0 {
            let ty = l.classes.load(name)?;
            c.extend([
                W::LocalGet(5),
                cast(array),
                W::I32Const(0),
                W::ArrayGet(array),
                W::Call(l.class_mirror(ty).1),
                W::RefEq,
                W::If(EMPTY),
            ]);
            if self.cyclic(name, &mut BTreeSet::new(), &mut done) {
                throw(B(GroupException), l, c);
            } else {
                visits::ensure(l, c)?;
                cascade::sequence_frame(empty, l, c)?;
                for step in steps {
                    let ty = l.classes.load(step)?;
                    c.extend((0..5).map(W::LocalGet));
                    c.extend([
                        W::Call(l.class_mirror(ty).1),
                        W::ArrayNewFixed {
                            array_type_index: array,
                            array_size: 1,
                        },
                        W::LocalGet(FRAME),
                        W::LocalGet(visits::CACHE),
                        W::Call(scan),
                        W::LocalTee(TEMP),
                        W::Call(empty),
                        W::I32Eqz,
                        W::BrIf(1),
                    ]);
                }
                c.extend([W::LocalGet(RESULT), W::Return]);
            }
            c.push(W::End);
        }
        // An ordinary group falls through to the normal scan. A failed
        // sequence leaves the first nonempty step in TEMP.
        c.extend([
            W::Br(1),
            W::End,
            W::LocalGet(FRAME),
            W::RefIsNull,
            W::If(EMPTY),
            W::LocalGet(TEMP),
            W::Return,
            W::End,
        ]);
        merge_result(merge, c);
        c.extend([W::LocalGet(RESULT), W::Return, W::End, W::End]);
        Ok(())
    }
}

// Cascades can already have recorded the failures in the same set.
fn merge_result(merge: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(RESULT),
        W::LocalGet(TEMP),
        W::RefEq,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(RESULT),
        W::LocalGet(TEMP),
        W::Call(merge),
        W::Drop,
        W::End,
    ]);
}

// Before the bean or executable scan starts these locals are free. The
// recursive calls below have their own locals and independent failure sets.
const SELECTED: u32 = index::EL_LEFT;
const PLAIN: u32 = index::EL_RIGHT;
const COUNT: u32 = sequence_default::FAILED;
const GROUPS: u32 = 5;

fn each_group(array: u32, c: &mut Code, body: impl FnOnce(&mut Code)) {
    use index::INDEX;
    c.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(EMPTY),
        W::LocalGet(GROUPS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(TEMP),
    ]);
    body(c);
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(GROUPS),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
}

impl Sequences {
    fn mixed<R: Read + Seek>(
        &self,
        array: u32,
        scan: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        const TEST: &str = "(Ljava/lang/Object;)Z";
        let add = virtual_call(J(C::Set), "add", TEST, l)?;
        let contains = virtual_call(J(C::Set), "contains", TEST, l)?;
        let remove = virtual_call(J(C::Set), "remove", TEST, l)?;
        let merge = virtual_call(J(C::Set), "addAll", "(Ljava/util/Collection;)Z", l)?;
        let mut select = Code::new();
        let mut done = BTreeSet::new();
        for name in self.0.keys() {
            let ty = l.classes.load(name)?;
            select.extend([W::LocalGet(TEMP), W::Call(l.class_mirror(ty).1), W::RefEq]);
            if self.cyclic(name, &mut BTreeSet::new(), &mut done) {
                select.push(W::If(EMPTY));
                throw(B(GroupException), l, &mut select);
                select.push(W::End);
            } else {
                select.push(W::BrIf(0));
            }
        }
        let mut init = Code::new();
        custom::metadata::collection(J(C::HashSet), SELECTED, l, &mut init)?;
        // Count ordinary groups, allocating a set only on the first sequence.
        c.extend([W::I32Const(0), W::LocalSet(COUNT)]);
        each_group(array, c, |c| {
            c.extend([W::Block(EMPTY), W::Block(EMPTY)]);
            c.extend(select);
            c.extend([
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(COUNT),
                W::Br(1),
                W::End,
                W::LocalGet(SELECTED),
                W::RefIsNull,
                W::If(EMPTY),
            ]);
            c.extend(init);
            c.extend([
                W::End,
                W::LocalGet(SELECTED),
                W::LocalGet(TEMP),
                W::Call(add),
                W::Drop,
                W::End,
            ]);
        });
        // No sequence means the ordinary scan can use the original array.
        c.extend([W::LocalGet(SELECTED), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
        visits::ensure(l, c)?;
        c.extend([
            W::LocalGet(COUNT),
            W::If(EMPTY),
            W::LocalGet(COUNT),
            W::ArrayNewDefault(array),
            W::LocalSet(PLAIN),
            W::I32Const(0),
            W::LocalSet(COUNT),
        ]);
        each_group(array, c, |c| {
            c.extend([
                W::LocalGet(SELECTED),
                W::LocalGet(TEMP),
                W::Call(contains),
                W::I32Eqz,
                W::If(EMPTY),
                W::LocalGet(PLAIN),
                cast(array),
                W::LocalGet(COUNT),
                W::LocalGet(TEMP),
                W::ArraySet(array),
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(COUNT),
                W::End,
            ]);
        });
        c.extend((0..5).map(W::LocalGet));
        c.extend([
            W::LocalGet(PLAIN),
            W::LocalGet(FRAME),
            W::LocalGet(visits::CACHE),
            W::Call(scan),
            W::LocalSet(RESULT),
            W::End,
        ]);
        // Remove on use to preserve request order without repeating a sequence.
        each_group(array, c, |c| {
            c.extend([
                W::LocalGet(SELECTED),
                W::LocalGet(TEMP),
                W::Call(remove),
                W::If(EMPTY),
            ]);
            c.extend((0..5).map(W::LocalGet));
            c.extend([
                W::LocalGet(TEMP),
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: 1,
                },
                W::LocalGet(FRAME),
                W::LocalGet(visits::CACHE),
                W::Call(scan),
                W::LocalSet(TEMP),
            ]);
            merge_result(merge, c);
            c.push(W::End);
        });
        c.extend([W::LocalGet(RESULT), W::Return, W::End]);
        Ok(())
    }
}

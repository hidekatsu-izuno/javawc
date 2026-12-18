//! A single explicitly requested group sequence runs one validation pass per
//! step. A violation anywhere in the bean graph ends the sequence.
use super::index::TEMP;
use super::*;
use crate::java::classfile::{AnnotationValue as A, ClassFile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Sequences(BTreeMap<String, Vec<String>>, BTreeMap<String, Vec<String>>);
impl Sequences {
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
            W::LocalGet(6),
            W::RefIsNull,
            W::LocalGet(5),
            cast(array),
            W::ArrayLen,
            W::I32Const(1),
            W::I32Eq,
            W::I32And,
            W::If(EMPTY),
        ]);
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
                for step in steps {
                    let ty = l.classes.load(step)?;
                    c.extend((0..5).map(W::LocalGet));
                    c.extend([
                        W::Call(l.class_mirror(ty).1),
                        W::ArrayNewFixed {
                            array_type_index: array,
                            array_size: 1,
                        },
                        W::RefNull(NULL_REF),
                        W::Call(scan),
                        W::LocalTee(TEMP),
                        W::Call(empty),
                        W::I32Eqz,
                        W::If(EMPTY),
                        W::LocalGet(TEMP),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([W::LocalGet(super::index::RESULT), W::Return]);
            }
            c.push(W::End);
        }
        c.push(W::End);
        Ok(())
    }
}

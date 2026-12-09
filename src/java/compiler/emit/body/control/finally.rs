use anyhow::{Context, Result};

use super::super::super::classfile::ExceptionHandler;
use super::super::{Assignment, Local};
use super::{Assignments, BodyEmitter, Label, slots, type_offset};

const THROWABLE: &str = "Ljava/lang/Throwable;";

#[derive(Eq, PartialEq)]
pub(in crate::java::compiler::emit::body) enum Completion {
    Jump(Label),
    Break(Label),
    Yield(Label, String),
    Return,
}

impl Completion {
    fn target(&self) -> Option<Label> {
        match *self {
            Self::Jump(label) | Self::Break(label) | Self::Yield(label, _) => Some(label),
            Self::Return => None,
        }
    }

    fn payload<'a>(&'a self, result: &'a str) -> Option<&'a str> {
        match self {
            Self::Yield(_, descriptor) => Some(descriptor),
            Self::Return if result != "V" => Some(result),
            _ => None,
        }
    }
}

pub(super) struct Cleanup {
    payload_slot: u16,
    exits: Vec<(Completion, Label)>,
}

pub(super) struct ProtectedCleanup {
    join: Label,
    scope: usize,
    payload_slot: u16,
    start: usize,
    entry: Assignments,
    writes_start: usize,
    thrown_start: usize,
}

impl BodyEmitter<'_, '_, '_> {
    pub(in crate::java::compiler::emit::body) fn complete(
        &mut self,
        completion: Completion,
    ) -> Result<()> {
        let depth = completion
            .target()
            .map_or(0, |label| self.flow.labels[label.0].cleanup_depth);
        if depth < self.flow.cleanups.len() {
            let cleanup = self.flow.cleanups.last().expect("active cleanup");
            if let Some(descriptor) = completion.payload(self.result) {
                self.code.local(
                    0x36 + type_offset(descriptor),
                    cleanup.payload_slot,
                    slots(descriptor),
                    0,
                )?;
            }
            let exit = if let Some((_, label)) =
                cleanup.exits.iter().find(|(exit, _)| *exit == completion)
            {
                *label
            } else {
                let label = self.flow.label();
                self.flow
                    .cleanups
                    .last_mut()
                    .expect("active cleanup")
                    .exits
                    .push((completion, label));
                label
            };
            return self.jump(exit);
        }

        match completion {
            Completion::Return => {
                self.require_initialized_finals()?;
                let opcode = if self.result == "V" {
                    0xb1
                } else {
                    0xac + type_offset(self.result)
                };
                self.code.op(&[opcode], slots(self.result), 0)?;
                self.reachable = false;
            }
            Completion::Break(label) => {
                let target = self
                    .flow
                    .targets
                    .iter_mut()
                    .rev()
                    .find(|target| target.exit == label)
                    .context("missing break target")?;
                target.break_reached = true;
                self.jump(label)?;
            }
            Completion::Jump(label) => self.jump(label)?,
            Completion::Yield(label, _) => {
                self.jump(label)?;
                self.code.enter_block(0);
            }
        }
        Ok(())
    }

    pub(super) fn begin_cleanup(&mut self) -> Result<ProtectedCleanup> {
        let join = self.flow.label();
        let scope = self.scope.len();
        let payload_slot = self.next_slot;
        self.next_slot = payload_slot
            .checked_add(2)
            .context("too many local slots for cleanup")?;
        self.max_locals = self.max_locals.max(self.next_slot);
        let start = self.code.position();
        let entry = self.assignments();
        let writes_start = self.write_count();
        let thrown_start = self.thrown.len();
        self.flow.cleanups.push(Cleanup {
            payload_slot,
            exits: Vec::new(),
        });
        Ok(ProtectedCleanup {
            join,
            scope,
            payload_slot,
            start,
            entry,
            writes_start,
            thrown_start,
        })
    }

    pub(super) fn end_cleanup(
        &mut self,
        protected: ProtectedCleanup,
        emit_cleanup: impl Fn(&mut Self, Option<u16>) -> Result<()>,
    ) -> Result<()> {
        let ProtectedCleanup {
            join,
            scope,
            payload_slot,
            start,
            entry,
            writes_start,
            thrown_start,
        } = protected;
        let next_slot = self.next_slot;
        if self.reachable {
            self.complete(Completion::Jump(join))?;
        }
        let cleanup = self.flow.cleanups.pop().expect("active cleanup");
        let end = self.code.position();
        let handler_entry = self.catch_assignments(entry, writes_start);

        // The exceptional copy also checks the finally block with the
        // assignment state common to every entrance to the finally block.
        self.restore_assignments(&handler_entry);
        let throwable = self.verification_type(THROWABLE)?;
        self.frame(vec![throwable])?;
        self.code.enter_block(1);
        self.reachable = true;
        self.code.local(0x3a, payload_slot, 1, 0)?; // astore
        self.bind_finally_value(payload_slot, THROWABLE);
        let cleanup_thrown_start = self.thrown.len();
        emit_cleanup(self, Some(payload_slot))?;
        let checked_exit = self.reachable.then(|| self.assignments());
        if checked_exit.is_none() {
            self.thrown.drain(thrown_start..cleanup_thrown_start);
        }
        let checked_throws = self.thrown.len();
        if self.reachable {
            self.code.local(0x19, payload_slot, 0, 1)?; // aload
            self.code.op(&[0xbf], 1, 0)?; // athrow
            self.reachable = false;
        }
        self.end_scope(scope, next_slot);
        self.handlers.push(ExceptionHandler {
            start,
            end,
            target: end,
            class: 0,
            annotations: Default::default(),
        });

        // Pending transfers run outside the protected range so that a throw
        // from finally goes to an enclosing handler, never back to this one.
        for (completion, label) in cleanup.exits {
            let payload = completion.payload(self.result);
            if let Some(descriptor) = payload {
                self.bind_finally_value(payload_slot, descriptor);
            }
            self.mark(label)?;
            emit_cleanup(self, None)?;
            self.thrown.truncate(checked_throws);
            if self.reachable {
                if let Some(checked) = &checked_exit {
                    self.restrict_finally_unassignment(checked);
                }
                if let Some(descriptor) = payload {
                    self.code.local(
                        0x15 + type_offset(descriptor),
                        payload_slot,
                        0,
                        slots(descriptor),
                    )?;
                }
                self.complete(completion)?;
            }
            self.end_scope(scope, next_slot);
        }
        self.end_scope(scope, payload_slot);
        self.mark(join)
    }

    fn bind_finally_value(&mut self, slot: u16, descriptor: &str) {
        let name = format!("#finally{slot}");
        self.scope.push(name.clone());
        self.locals
            .insert(name, Local::assigned(slot, descriptor.into(), true, None));
    }

    fn restrict_finally_unassignment(&mut self, checked: &Assignments) {
        let locals = self
            .locals
            .values_mut()
            .filter_map(|local| local.assignment_id.map(|id| (id, &mut local.assignment)));
        let fields = self
            .final_fields
            .values_mut()
            .map(|field| (field.id, &mut field.assignment));
        for (id, assignment) in locals.chain(fields) {
            if checked
                .get(&id)
                .is_some_and(|state| !state.definitely_unassigned())
            {
                *assignment = match *assignment {
                    Assignment::Unassigned => Assignment::MaybeAssigned,
                    Assignment::Vacuous => Assignment::Assigned,
                    other => other,
                };
            }
        }
    }
}

use std::collections::{HashMap, HashSet};

use anyhow::{Result, ensure};

use super::{Assignment, BodyEmitter, ControlFlow, Label};
use crate::java::compiler::emit::body::{FinalField, Local, LocalUse};

// A local declaration has its own ID even if its JVM slot is reused later.
pub(in crate::java::compiler::emit::body) type Assignments = HashMap<usize, Assignment>;

#[derive(Default)]
pub(super) struct LoopEntry {
    unassigned: HashSet<usize>,
    repeated_assignments: Vec<usize>,
}

fn merge(left: &mut Assignments, right: &Assignments) {
    for (id, state) in left.iter_mut() {
        *state = merge_state(*state, right.get(id).copied().unwrap_or_default());
    }
    for (&id, &state) in right {
        left.entry(id)
            .or_insert_with(|| merge_state(Assignment::Unassigned, state));
    }
}

fn merge_state(left: Assignment, right: Assignment) -> Assignment {
    match (left, right) {
        (Assignment::Vacuous, other) | (other, Assignment::Vacuous) => other,
        (left, right) if left == right => left,
        _ => Assignment::MaybeAssigned,
    }
}

impl Local {
    fn note_reassignment(&self, name: &str) -> Result<()> {
        ensure!(!self.is_final, "assignment to a final variable {name}");
        ensure!(
            self.usage.get() != LocalUse::Captured,
            "assignment to a captured variable: {name}"
        );
        ensure!(
            self.usage.get() != LocalUse::Resource,
            "assignment to a variable used as a try-with-resources resource: {name}"
        );
        self.usage.set(LocalUse::Written);
        Ok(())
    }
}

impl ControlFlow {
    pub(in crate::java::compiler::emit::body) fn assignment_id(&mut self) -> usize {
        let id = self.next_assignment_id;
        self.next_assignment_id += 1;
        id
    }
}

impl BodyEmitter<'_, '_, '_> {
    pub(in crate::java::compiler::emit) fn track_blank_finals(
        &mut self,
        is_static: bool,
        assigned: bool,
    ) {
        self.initializing_finals = true;
        for (name, &static_field) in &self.class.blank_finals {
            if is_static == static_field {
                self.final_fields.insert(
                    name.clone(),
                    FinalField {
                        id: self.flow.assignment_id(),
                        assignment: if assigned {
                            Assignment::Assigned
                        } else {
                            Assignment::Unassigned
                        },
                    },
                );
            }
        }
    }

    pub(in crate::java::compiler::emit::body) fn assign_final(&mut self, name: &str) -> Result<()> {
        let field = self
            .final_fields
            .get_mut(name)
            .expect("tracked blank final field");
        ensure!(
            field.assignment.definitely_unassigned(),
            "final field {name} may already have been assigned"
        );
        field.assignment = Assignment::Assigned;
        self.flow.writes.push(field.id);
        Ok(())
    }

    pub(in crate::java::compiler::emit::body) fn assign_local(
        &mut self,
        name: Option<&str>,
        update: bool,
    ) -> Result<()> {
        let Some(name) = name else {
            return Ok(());
        };
        let local = self
            .locals
            .get_mut(name)
            .expect("assignment target in scope");
        let first_assignment = !update
            && local.assignment.definitely_unassigned()
            && (local.blank || (local.assignment == Assignment::Vacuous && !local.is_final));
        if !first_assignment {
            local.note_reassignment(name)?;
        }
        local.assignment = Assignment::Assigned;
        if let Some(id) = local.assignment_id {
            self.flow.writes.push(id);
        }
        Ok(())
    }

    pub(in crate::java::compiler::emit::body) fn assignments(&self) -> Assignments {
        self.locals
            .values()
            .filter_map(|local| local.assignment_id.map(|id| (id, local.assignment)))
            .chain(
                self.final_fields
                    .values()
                    .map(|field| (field.id, field.assignment)),
            )
            .collect()
    }

    pub(in crate::java::compiler::emit::body) fn restore_assignments(
        &mut self,
        state: &Assignments,
    ) {
        for local in self.locals.values_mut() {
            if let Some(id) = local.assignment_id {
                local.assignment = state.get(&id).copied().unwrap_or_default();
            }
        }
        for field in self.final_fields.values_mut() {
            field.assignment = state.get(&field.id).copied().unwrap_or_default();
        }
    }

    pub(super) fn branch_assignments(&mut self, label: Label) -> Result<()> {
        if let Some(entry) = &mut self.flow.labels[label.0].loop_entry {
            // Analyze unassignment on the loop's first pass, then check
            // whether any writes can reach a later iteration.
            for (name, local) in &self.locals {
                if let Some(id) = local.assignment_id
                    && !local.assignment.definitely_unassigned()
                    && entry.unassigned.remove(&id)
                {
                    local.note_reassignment(name)?;
                    entry.repeated_assignments.push(id);
                }
            }
            for (name, field) in &self.final_fields {
                ensure!(
                    field.assignment.definitely_unassigned()
                        || !entry.unassigned.contains(&field.id),
                    "final field {name} may be assigned again in the loop"
                );
            }
        } else if self.flow.labels[label.0].offset.is_none() {
            let current = self.assignments();
            let target = &mut self.flow.labels[label.0];
            target.last_predecessor = self.code.position();
            if let Some(incoming) = &mut target.assignments {
                merge(incoming, &current);
            } else {
                target.assignments = Some(current);
            }
        }
        Ok(())
    }

    pub(super) fn join_assignments(&mut self, label: Label) {
        if let Some(mut incoming) = self.flow.labels[label.0].assignments.take() {
            if self.reachable {
                merge(&mut incoming, &self.assignments());
            }
            self.restore_assignments(&incoming);
        }
    }

    pub(super) fn mark_loop_head(&mut self, label: Label) -> Result<()> {
        self.mark(label)?;
        let unassigned = self
            .locals
            .values()
            .filter(|local| local.assignment.definitely_unassigned())
            .filter_map(|local| local.assignment_id)
            .chain(
                self.final_fields
                    .values()
                    .filter(|field| field.assignment.definitely_unassigned())
                    .map(|field| field.id),
            )
            .collect();
        self.flow.labels[label.0].loop_entry = Some(LoopEntry {
            unassigned,
            ..LoopEntry::default()
        });
        Ok(())
    }

    pub(super) fn close_loop(&mut self, head: Label) {
        let start = self.flow.labels[head.0].offset.unwrap();
        let entry = self.flow.labels[head.0].loop_entry.take().unwrap();
        for id in entry.repeated_assignments {
            // Exit edges emitted before the back edge may also be taken
            // after a repeating iteration.
            for label in &mut self.flow.labels {
                if label.offset.is_none()
                    && label.last_predecessor >= start
                    && let Some(state) = label
                        .assignments
                        .as_mut()
                        .and_then(|states| states.get_mut(&id))
                {
                    *state = merge_state(*state, Assignment::Assigned);
                }
            }
            if let Some(local) = self
                .locals
                .values_mut()
                .find(|local| local.assignment_id == Some(id))
            {
                local.assignment = merge_state(local.assignment, Assignment::Assigned);
            }
        }
    }

    pub(in crate::java::compiler::emit::body) fn write_count(&self) -> usize {
        self.flow.writes.len()
    }

    pub(in crate::java::compiler::emit::body) fn catch_assignments(
        &self,
        mut entry: Assignments,
        writes_start: usize,
    ) -> Assignments {
        // The handler can run before any instruction in the protected range
        // has completed, or after a write in that range.
        for id in &self.flow.writes[writes_start..] {
            if let Some(state) = entry.get_mut(id) {
                *state = merge_state(*state, Assignment::Assigned);
            }
        }
        entry
    }
}

use anyhow::{Result, ensure};

use crate::java::compiler::{
    resolve::Class,
    syntax::expression::{BindingType, Pattern, PatternKind},
};

use super::BodyEmitter;

type PatternRow<'a> = Vec<Option<&'a Pattern>>;

impl BodyEmitter<'_, '_, '_> {
    pub(super) fn exhaustive_patterns(
        &self,
        descriptor: &str,
        patterns: &[&Pattern],
    ) -> Result<bool> {
        let rows: Vec<_> = patterns
            .iter()
            .map(|&pattern| vec![Some(pattern)])
            .collect();
        self.cover_pattern_columns(&[descriptor.to_owned()], &rows, 0)
    }

    fn cover_pattern_columns(
        &self,
        columns: &[String],
        rows: &[PatternRow<'_>],
        depth: usize,
    ) -> Result<bool> {
        if rows.is_empty() {
            return Ok(false);
        }
        if columns.is_empty() || rows.iter().any(|row| row.iter().all(Option::is_none)) {
            return Ok(true);
        }
        ensure!(
            depth < 512,
            "pattern exhaustiveness analysis is too deeply nested"
        );
        let (column, tail) = columns.split_first().unwrap();
        let mut unconditional = Vec::new();
        let mut records = Vec::new();
        for row in rows {
            match row[0] {
                None => unconditional.push(row[1..].to_vec()),
                Some(pattern) if self.pattern_covers(pattern, column)? => {
                    unconditional.push(row[1..].to_vec())
                }
                Some(Pattern {
                    kind: PatternKind::Record { ty, components },
                    ..
                }) if self.descriptor(ty, 0)? == *column => {
                    records.push((components, &row[1..]));
                }
                _ => {}
            }
        }
        if self.cover_pattern_columns(tail, &unconditional, depth + 1)? {
            return Ok(true);
        }

        let Some(class) = self.pattern_descriptor_class(column) else {
            return Ok(false);
        };
        let resolver = self.class.resolver;
        if resolver.is_abstract_type(class)
            && let Some(children) = resolver.permitted_classes(class).map_err(|error| {
                anyhow::anyhow!("cannot determine permitted subclasses: {error:?}")
            })?
        {
            let mut specialized = columns.to_vec();
            for child in children {
                let Some(child) = child else {
                    return Ok(false);
                };
                specialized[0] = format!("L{};", self.class.internal_name(child));
                if !self.cover_pattern_columns(&specialized, rows, depth + 1)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if records.is_empty() {
            return Ok(false);
        }
        let members = resolver
            .record_accessors(class)
            .map_err(|error| anyhow::anyhow!("cannot read record components: {error:?}"))?
            .unwrap_or_default();
        let mut specialized: Vec<String> = members
            .into_iter()
            .map(|(_, descriptor)| descriptor)
            .collect();
        let width = specialized.len();
        specialized.extend_from_slice(tail);
        let mut expanded = Vec::with_capacity(records.len() + unconditional.len());
        for (components, rest) in records {
            ensure!(
                components.len() == width,
                "wrong number of components in record pattern"
            );
            expanded.push(
                components
                    .iter()
                    .map(Some)
                    .chain(rest.iter().copied())
                    .collect(),
            );
        }
        for rest in unconditional {
            expanded.push(std::iter::repeat_n(None, width).chain(rest).collect());
        }
        self.cover_pattern_columns(&specialized, &expanded, depth + 1)
    }

    fn pattern_descriptor_class(&self, descriptor: &str) -> Option<Class> {
        let name = descriptor.strip_prefix('L')?.strip_suffix(';')?;
        self.class
            .resolver
            .class_from_descriptor(self.class.source, name)
    }

    pub(super) fn unconditional_pattern(
        &self,
        pattern: &Pattern,
        descriptor: &str,
    ) -> Result<bool> {
        if matches!(pattern.kind, PatternKind::Record { .. }) {
            return Ok(false);
        }
        self.pattern_covers(pattern, descriptor)
    }

    pub(super) fn pattern_dominates(
        &self,
        left: &Pattern,
        right: &Pattern,
        descriptor: &str,
    ) -> Result<bool> {
        let right_type = match &right.kind {
            PatternKind::Binding {
                ty: BindingType::Explicit(ty),
                ..
            }
            | PatternKind::Record { ty, .. } => self.annotated_type(ty, 0)?.0,
            _ => descriptor.to_owned(),
        };
        let PatternKind::Record {
            ty,
            components: left,
        } = &left.kind
        else {
            return self.unconditional_pattern(left, &right_type);
        };
        let PatternKind::Record {
            components: right, ..
        } = &right.kind
        else {
            return Ok(false);
        };
        let class = self.class_type(ty)?;
        if right_type != format!("L{};", self.class.internal_name(class))
            || left.len() != right.len()
        {
            return Ok(false);
        }
        let components = self
            .class
            .resolver
            .record_accessors(class)
            .map_err(|error| anyhow::anyhow!("cannot read record components: {error:?}"))?
            .unwrap_or_default();
        if left.len() != components.len() {
            return Ok(false);
        }
        for ((left, right), (_, field)) in left.iter().zip(right).zip(components) {
            if !self.pattern_dominates(left, right, &field)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

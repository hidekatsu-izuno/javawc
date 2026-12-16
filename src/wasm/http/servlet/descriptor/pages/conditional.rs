//! Build a branch tree while processing the translation unit in source order.
//! Static includes share the enclosing tag stack.
use super::{Page, Part, Value};
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeMap, mem};

pub(super) struct Open {
    pub tag: String,
    pub path: String,
    pub line: usize,
    parent: Vec<Part>,
    action: Action,
}

enum Action {
    If(Value),
    Choose {
        branches: Vec<(Vec<Part>, Value, Vec<Part>)>,
        otherwise: Option<(Vec<Part>, Vec<Part>)>,
    },
    When(Value),
    Otherwise,
}

impl Page<'_> {
    pub(super) fn conditional(
        &mut self,
        tag: String,
        kind: &str,
        mut attrs: BTreeMap<&str, &str>,
        path: &str,
        line: usize,
    ) -> Result<()> {
        ensure!(self.open.len() < 64, "JSTL tag nesting limit exceeded");
        let action = match kind {
            "if" | "when" => {
                let test = attrs
                    .remove("test")
                    .with_context(|| format!("missing {tag} test"))?;
                let test = self.attribute(test)?;
                if kind == "if" {
                    Action::If(test)
                } else {
                    Action::When(test)
                }
            }
            "choose" => Action::Choose {
                branches: Vec::new(),
                otherwise: None,
            },
            "otherwise" => Action::Otherwise,
            _ => bail!("unsupported JSTL action {tag}"),
        };
        ensure!(attrs.is_empty(), "unsupported {tag} attribute");
        let branch = matches!(action, Action::When(_) | Action::Otherwise);
        if let Some(Open {
            action:
                Action::Choose {
                    branches,
                    otherwise,
                },
            ..
        }) = self.open.last()
        {
            ensure!(branch, "expected when or otherwise inside choose");
            ensure!(otherwise.is_none(), "otherwise must be last in choose");
            ensure!(
                kind != "otherwise" || !branches.is_empty(),
                "otherwise requires a preceding when"
            );
            self.check_spacing()?;
        } else {
            ensure!(!branch, "{tag} requires an enclosing choose");
        }
        self.open.push(Open {
            tag,
            path: path.into(),
            line,
            action,
            parent: mem::take(&mut self.parts),
        });
        Ok(())
    }

    fn check_spacing(&self) -> Result<()> {
        ensure!(
            self.parts
                .iter()
                .all(|p| matches!(p, Part::Text(s) if s.trim().is_empty())),
            "unexpected content inside choose"
        );
        Ok(())
    }

    pub(super) fn close_tag(&mut self, tag: &str) -> Result<()> {
        let open = self
            .open
            .pop()
            .with_context(|| format!("unexpected closing tag {tag}"))?;
        ensure!(
            open.tag == tag,
            "expected closing tag {}, found {tag}",
            open.tag
        );
        if matches!(open.action, Action::Choose { .. }) {
            self.check_spacing()?;
        }
        let body = mem::replace(&mut self.parts, open.parent);
        match open.action {
            Action::If(test) => self.parts.push(Part::Choose {
                branches: vec![(vec![], test, body)],
                otherwise: None,
            }),
            Action::Choose {
                branches,
                otherwise,
            } => {
                ensure!(!branches.is_empty(), "choose requires at least one when");
                self.parts.push(Part::Choose {
                    branches,
                    otherwise,
                });
                self.parts.extend(body);
            }
            branch => {
                let Some(Open {
                    action:
                        Action::Choose {
                            branches,
                            otherwise,
                        },
                    ..
                }) = self.open.last_mut()
                else {
                    bail!("missing parent choose");
                };
                if let Action::When(test) = branch {
                    branches.push((mem::take(&mut self.parts), test, body));
                } else {
                    *otherwise = Some((mem::take(&mut self.parts), body));
                }
            }
        }
        Ok(())
    }
}

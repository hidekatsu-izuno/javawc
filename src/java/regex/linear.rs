//! Thompson eligibility shared by constant-pattern analysis and Pattern.compile.
//! These are expansion costs for an optional optimization, never Java limits.
use super::parse::{Anchor, Atom, Node};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    // A straight line with no choices to revisit.
    Straight,
    Ordered,
    General,
}

struct Shape {
    nullable: bool,
    branches: usize,
    cost: usize,
}

fn shape(node: &Node) -> Option<Shape> {
    let mut result = Shape {
        nullable: false,
        branches: 0,
        cost: 1,
    };
    match node {
        Node::Atom(Atom::Rune(_) | Atom::Dot(_)) => {}
        Node::Atom(Atom::Anchor(anchor, _))
            if !matches!(anchor, Anchor::Word(_) | Anchor::Grapheme) =>
        {
            result.nullable = true;
        }
        Node::Group(_, body) => {
            result = shape(body)?;
            result.cost += 2;
        }
        Node::Choice(children) | Node::Sequence(children) => {
            let choice = matches!(node, Node::Choice(_));
            result.nullable = !choice;
            if choice {
                result.branches = children.len().saturating_sub(1);
                result.cost += result.branches;
            }
            for child in children {
                let part = shape(child)?;
                result.nullable = if choice {
                    result.nullable || part.nullable
                } else {
                    result.nullable && part.nullable
                };
                result.cost += part.cost;
                result.branches += part.branches;
            }
        }
        Node::Repeat { node, min, max, .. } => {
            let body = shape(node)?;
            // Stalling iterations have Java-specific group semantics.
            if body.nullable && *max > 1 {
                return None;
            }
            result.nullable = *min == 0 || body.nullable;
            let copies = if *max == usize::MAX {
                (*min).max(1)
            } else {
                *max
            };
            result.cost = (body.cost + 1).saturating_mul(copies).max(1);
            result.branches = body
                .branches
                .saturating_mul(copies)
                .saturating_add(usize::from(min != max));
        }
        _ => return None,
    }
    (result.cost <= 4096).then_some(result)
}

pub fn plan(node: &Node) -> Plan {
    match shape(node) {
        None => Plan::General,
        Some(shape) if shape.branches == 0 => Plan::Straight,
        Some(_) => Plan::Ordered,
    }
}

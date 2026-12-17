//! EL collection literals are mutable. Keep the construction instructions in
//! the servlet, with a fresh object each time execution reaches the literal.
use super::{Code, Helpers, Pool, Value};
use anyhow::Result;

pub(crate) enum Collection {
    List(Vec<Value>),
    Set(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

impl Collection {
    pub(super) fn emit(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        let class = match self {
            Self::List(_) => "java/util/ArrayList",
            Self::Set(_) => "java/util/HashSet",
            Self::Map(_) => "java/util/HashMap",
        };
        code.indexed(0xbb, pool.class(class)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        code.indexed(0xb7, pool.member(10, class, "<init>", "()V")?, 1, 0)?;
        match self {
            Self::List(values) | Self::Set(values) => {
                for value in values {
                    code.op(&[0x59], 1, 2)?;
                    value.emit_raw(pool, code, helpers)?;
                    code.indexed(
                        0xb6,
                        pool.member(10, class, "add", "(Ljava/lang/Object;)Z")?,
                        2,
                        1,
                    )?;
                    code.op(&[0x57], 1, 0)?;
                }
            }
            Self::Map(entries) => {
                for (key, value) in entries {
                    code.op(&[0x59], 1, 2)?;
                    key.emit_raw(pool, code, helpers)?;
                    value.emit_raw(pool, code, helpers)?;
                    code.indexed(
                        0xb6,
                        pool.member(
                            10,
                            class,
                            "put",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        )?,
                        3,
                        1,
                    )?;
                    code.op(&[0x57], 1, 0)?;
                }
            }
        }
        Ok(())
    }
}

// Collection keys use Java wrapper equality, not EL numeric coercion.
// In particular Long(1) differs from Double(1), and Double distinguishes
// signed zeros while treating all NaNs as equal.
#[derive(Eq, PartialEq, Hash)]
enum Scalar<'a> {
    Null,
    String(&'a str),
    Long(i64),
    Double(u64),
    Boolean(bool),
}

fn scalar(value: &Value) -> Option<Scalar<'_>> {
    Some(match value {
        Value::Null => Scalar::Null,
        Value::Literal(s) => Scalar::String(s),
        Value::Integer(i) => Scalar::Long(*i),
        Value::Double(n) => Scalar::Double(if n.is_nan() {
            f64::NAN.to_bits()
        } else {
            n.to_bits()
        }),
        Value::Boolean(b) => Scalar::Boolean(*b),
        _ => return None,
    })
}

impl Collection {
    // Removing a collection must never suppress evaluation of a member.
    // Even an element discarded by a duplicate map key can throw.
    pub(crate) fn constant_len(&self) -> Option<usize> {
        use std::collections::HashSet;
        match self {
            Self::List(items) => items
                .iter()
                .all(|v| scalar(v).is_some())
                .then_some(items.len()),
            Self::Set(items) => Some(
                items
                    .iter()
                    .map(scalar)
                    .collect::<Option<HashSet<_>>>()?
                    .len(),
            ),
            Self::Map(entries) => Some(
                entries
                    .iter()
                    .map(|(k, v)| {
                        scalar(v)?;
                        scalar(k)
                    })
                    .collect::<Option<HashSet<_>>>()?
                    .len(),
            ),
        }
    }

    pub(crate) fn indexed(self, key: Value) -> Value {
        match (&self, &key) {
            (Self::List(items), Value::Integer(i))
                if i32::try_from(*i).is_ok() && items.iter().all(|item| scalar(item).is_some()) =>
            {
                let Self::List(items) = self else {
                    unreachable!()
                };
                return items.into_iter().nth(*i as usize).unwrap_or(Value::Null);
            }
            (Self::Map(entries), _)
                if scalar(&key).is_some()
                    && entries
                        .iter()
                        .all(|(k, v)| scalar(k).is_some() && scalar(v).is_some()) =>
            {
                if matches!(key, Value::Null) {
                    return Value::Null;
                }
                let Self::Map(entries) = self else {
                    unreachable!()
                };
                return entries
                    .into_iter()
                    .rev()
                    .find(|(k, _)| scalar(k) == scalar(&key))
                    .map_or(Value::Null, |(_, v)| v);
            }
            _ => (),
        }
        Value::Index(Box::new(Value::Collection(self)), Box::new(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Double, Integer, Literal, Null};

    #[test]
    fn scalar_set_uses_wrapper_equality() {
        let values = Collection::Set(vec![
            Integer(1),
            Double(1.),
            Integer(1),
            Double(0.),
            Double(-0.),
            Null,
            Null,
            Double(f64::NAN),
            Double(-f64::NAN),
        ]);
        assert_eq!(values.constant_len(), Some(6));
    }

    #[test]
    fn duplicate_keys_and_out_of_range_indexes_fold_only_for_pure_inputs() {
        let map = Collection::Map(vec![
            (Integer(1), Integer(1)),
            (Literal("1".into()), Integer(2)),
            (Integer(1), Integer(3)),
        ]);
        assert_eq!(map.constant_len(), Some(2));
        assert!(matches!(map.indexed(Integer(1)), Integer(3)));
        assert!(matches!(
            Collection::List(vec![Null]).indexed(Integer(-1)),
            Null
        ));
        let dynamic = Collection::List(vec![
            Integer(1),
            Value::Parameter(Box::new(Literal("x".into()))),
        ]);
        assert_eq!(dynamic.constant_len(), None);
        assert!(matches!(dynamic.indexed(Integer(0)), Value::Index(..)));
    }
}

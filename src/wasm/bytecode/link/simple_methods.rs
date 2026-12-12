//! Summaries of verified application methods used by virtual dispatch.
//! Match complete lowered bodies so that a linkage check, monitor, exception
//! handler or extra instruction automatically rules out substitution.

use super::{
    BlockType, Body, Definition, DispatchTarget, HashMap, HeapType, NULL_REF, TAG, Task, W, narrow,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Summary {
    Empty,
    Int(i32),
    Long(i64),
    Float(u32),
    Double(u64),
    Null,
    Parameter(u32),
    Read(u32, u32),
    Write(u32, u32, &'static str),
}

impl Summary {
    fn recognize(body: &Body, arity: usize) -> Option<Self> {
        let code = body.decoded()?;
        let [
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(_),
            W::Throw(TAG),
            W::End,
            operations @ ..,
            W::Return,
            W::Unreachable,
            W::End,
        ] = code
        else {
            return None;
        };
        if body.trace.as_ref()?.entry != 6 || !body.loop_entries.is_empty() {
            return None;
        }
        match operations {
            [] => Some(Self::Empty),
            [W::I32Const(n)] => Some(Self::Int(*n)),
            [W::I64Const(n)] => Some(Self::Long(*n)),
            [W::F32Const(n)] => Some(Self::Float(n.bits())),
            [W::F64Const(n)] => Some(Self::Double(n.bits())),
            [W::RefNull(NULL_REF)] => Some(Self::Null),
            [W::LocalGet(index)] if (*index as usize) < arity => Some(Self::Parameter(*index)),
            [W::LocalGet(0), operations @ ..] => {
                let cast = operations
                    .iter()
                    .position(|op| matches!(op, W::RefCastNonNull(_)))?;
                let (before, rest) = operations.split_at(cast);
                let [W::RefCastNonNull(HeapType::Concrete(owner)), after @ ..] = rest else {
                    return None;
                };
                match (before, after) {
                    (
                        [],
                        [
                            W::StructGet {
                                struct_type_index,
                                field_index,
                            },
                        ],
                    ) if owner == struct_type_index => Some(Self::Read(*owner, *field_index)),
                    (
                        [W::LocalGet(1), conversion @ .., W::LocalSet(value)],
                        [
                            W::LocalGet(source),
                            W::StructSet {
                                struct_type_index,
                                field_index,
                            },
                        ],
                    ) if arity == 2
                        && owner == struct_type_index
                        && value == source
                        && *value >= arity as u32 =>
                    {
                        let descriptor = match conversion {
                            [] => "",
                            [W::I32Const(1), W::I32And] => "Z",
                            [W::I32Extend8S] => "B",
                            [W::I32Const(0xffff), W::I32And] => "C",
                            [W::I32Extend16S] => "S",
                            _ => return None,
                        };
                        Some(Self::Write(*owner, *field_index, descriptor))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The dispatcher already checked the receiver for null. All arguments
    /// were evaluated by its caller, including parameters that are unused.
    pub fn emit(self, code: &mut Vec<W<'static>>) {
        match self {
            Self::Empty => {}
            Self::Int(n) => code.push(W::I32Const(n)),
            Self::Long(n) => code.push(W::I64Const(n)),
            Self::Float(n) => code.push(W::F32Const(f32::from_bits(n).into())),
            Self::Double(n) => code.push(W::F64Const(f64::from_bits(n).into())),
            Self::Null => code.push(W::RefNull(NULL_REF)),
            Self::Parameter(index) => code.push(W::LocalGet(index)),
            Self::Read(owner, index) => code.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(owner)),
                W::StructGet {
                    struct_type_index: owner,
                    field_index: index,
                },
            ]),
            Self::Write(owner, index, descriptor) => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(owner)),
                    W::LocalGet(1),
                ]);
                code.extend(narrow(descriptor));
                code.push(W::StructSet {
                    struct_type_index: owner,
                    field_index: index,
                });
            }
        }
    }
}

pub(super) struct Summaries(HashMap<u32, Summary>);

impl Summaries {
    pub fn collect(queue: &[Task], definitions: &[Definition]) -> Self {
        let mut methods = HashMap::new();
        for (index, (task, definition)) in queue.iter().zip(definitions).enumerate() {
            if let (Task::Method(_), Definition::Method(signature, body)) = (task, definition)
                && let Some(summary) = Summary::recognize(body, signature.params.len())
            {
                methods.insert(index as u32, summary);
            }
        }
        Self(methods)
    }

    pub fn get(&self, target: DispatchTarget) -> Option<Summary> {
        match target {
            DispatchTarget::Method(index) => self.0.get(&index).copied(),
            DispatchTarget::Exception(_) => None,
        }
    }

    pub fn common(
        &self,
        mut cases: impl Iterator<Item = (u32, DispatchTarget)>,
    ) -> Option<Summary> {
        let first = self.get(cases.next()?.1)?;
        cases
            .all(|(_, target)| self.get(target) == Some(first))
            .then_some(first)
    }
}

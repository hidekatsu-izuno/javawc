use std::{
    collections::{HashMap, hash_map::Entry},
    io::{Read, Seek},
};

use wasm_encoder::{CodeSection, FunctionSection, ValType};

use super::super::{
    body::{Effect, Emission, FunctionTarget},
    function_types::FunctionTypes,
    identity,
};
use super::{
    Body, Call, DefinedDispatch, Definition, DispatchTarget, Linker, Signature, Task, Value,
};

mod literals;
pub(super) use literals::{LiteralPool, LiteralSlots};

const ARMS_PER_FUNCTION: u8 = 64;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum Kind {
    Reflection(Call),
    StringLiteral(Option<u32>),
}

#[derive(Default)]
struct Batch {
    arms: u8,
    signature: Option<Signature>,
    bodies: Vec<Body>,
    literals: Option<LiteralPool>,
}

#[derive(Eq, Hash, PartialEq)]
struct Dispatch {
    params: Vec<ValType>,
    result: Option<ValType>,
    null_pointer: u32,
    incompatible: Option<u32>,
    open: Option<DefinedDispatch>,
    builtin: Option<super::BuiltinDispatch>,
    synthetic: Option<super::SyntheticDispatch>,
    cases: Vec<(u32, DispatchTarget)>,
}

pub(super) struct Batches {
    first: u32,
    batches: Vec<Batch>,
    emitted: Vec<bool>,
}

impl Batches {
    pub fn plan<R: Read + Seek>(
        definitions: &mut [Definition],
        linker: &Linker<R>,
        summaries: &super::simple_methods::Summaries,
        resolved_interfaces: &HashMap<usize, u32>,
    ) -> (Vec<FunctionTarget>, Self) {
        let imports = definitions
            .iter()
            .filter(|definition| definition.is_import())
            .count() as u32;
        let mut next_import = 0;
        let mut next_direct = imports;
        let mut open = HashMap::<(Kind, &[ValType]), usize>::new();
        let mut batches: Vec<Batch> = Vec::new();
        let mut targets = Vec::with_capacity(definitions.len());
        let mut emitted = vec![true; definitions.len()];
        let mut dispatches = HashMap::new();
        let (empty_initializers, registrations) = linker.simplify_initializers(definitions);
        if definitions
            .iter()
            .any(|d| matches!(d, Definition::Method(_, b) if b.has_catches()))
        {
            let mut safe: Vec<_> = empty_initializers
                .iter()
                .map(|&empty| {
                    if empty {
                        Effect::Never
                    } else {
                        Effect::Unknown
                    }
                })
                .collect();
            for index in registrations {
                safe[index] = Effect::After(index as u32);
            }
            // Literal interning and stack capture only allocate/read GC
            // objects. Their host failures trap, never raising the Java tag.
            // Only built-in catch classes can bypass cross-image lookup
            // for a fresh exception allocated in this image.
            for (effect, definition) in safe.iter_mut().zip(definitions.iter()) {
                match definition {
                    Definition::StringLiteral { .. } => *effect = Effect::Never,
                    Definition::Array(super::ArrayHelper::Test(class), _)
                        if linker.classes.builtin(*class).is_some() =>
                    {
                        *effect = Effect::Test(*class);
                    }
                    _ => {}
                }
            }
            // Short call chains converge quickly. A cycle or an unclassified
            // target stays potentially throwing, even at the iteration limit.
            for _ in 0..4 {
                let mut changed = false;
                for (i, definition) in definitions.iter().enumerate().rev() {
                    if safe[i] == Effect::Unknown
                        && matches!(
                            linker.queue[i],
                            Task::Method(_) | Task::ArrayMethod(..) | Task::InternalMethod(..)
                        )
                        && let Definition::Method(_, body) = definition
                        && let Some(effect) = body.exception_effect(&safe)
                    {
                        safe[i] = effect;
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            for definition in definitions.iter_mut() {
                if let Definition::Method(_, body) = definition {
                    body.resolve_catches(&safe, |actual, expected| {
                        linker.classes.is_subclass(actual, expected)
                    });
                }
            }
        }
        for (index, (definition, task)) in definitions.iter().zip(&linker.queue).enumerate() {
            if let Definition::Virtual(
                signature,
                call,
                null_pointer,
                incompatible,
                open,
                builtin,
                synthetic,
            ) = definition
                // Callers with a mutable resolution flag must not share it.
                && !resolved_interfaces.contains_key(&index)
            {
                let dispatch = Dispatch {
                    params: signature.params.iter().copied().map(Value::wasm).collect(),
                    result: signature.result.map(Value::wasm),
                    null_pointer: *null_pointer,
                    incompatible: *incompatible,
                    open: *open,
                    builtin: *builtin,
                    synthetic: *synthetic,
                    cases: linker.virtual_cases(call, summaries).collect(),
                };
                match dispatches.entry(dispatch) {
                    Entry::Occupied(shared) => {
                        targets.push(FunctionTarget {
                            index: *shared.get(),
                            arm: None,
                            empty_initializer: false,
                        });
                        emitted[index] = false;
                        continue;
                    }
                    Entry::Vacant(new) => {
                        new.insert(next_direct);
                    }
                }
            }
            let key = match definition {
                Definition::ReflectAdapter(adapter) => {
                    let call = match task {
                        Task::ReflectAdapter(_, call) => *call,
                        Task::ReflectCallerAdapter(..) => Call::Invoke,
                        _ => unreachable!("reflective adapter task"),
                    };
                    Some((Kind::Reflection(call), adapter.body.locals()))
                }
                Definition::StringLiteral { slot, global, .. } => {
                    Some((Kind::StringLiteral(slot.map(|_| *global)), &[][..]))
                }
                _ => None,
            };
            if let Some(key) = key {
                let batch = open
                    .get(&key)
                    .copied()
                    .filter(|&index| {
                        batches[index].arms < ARMS_PER_FUNCTION
                            && !(matches!(key.0, Kind::StringLiteral(_))
                                && crate::wasm::split::enabled())
                    })
                    .unwrap_or_else(|| {
                        let index = batches.len();
                        batches.push(Batch::default());
                        open.insert(key, index);
                        index
                    });
                let arm = batches[batch].arms;
                batches[batch].arms += 1;
                targets.push(FunctionTarget {
                    index: batch as u32,
                    arm: Some(arm),
                    empty_initializer: false,
                });
            } else {
                let next = if definition.is_import() {
                    &mut next_import
                } else {
                    &mut next_direct
                };
                targets.push(FunctionTarget {
                    index: *next,
                    arm: None,
                    empty_initializer: empty_initializers[index],
                });
                *next += 1;
            }
        }
        for target in &mut targets {
            if target.arm.is_some() {
                target.index += next_direct;
            }
        }
        (
            targets,
            Self {
                first: next_direct,
                batches,
                emitted,
            },
        )
    }

    pub fn emits(&self, logical_index: usize) -> bool {
        self.emitted[logical_index]
    }

    pub fn function_count(&self) -> u32 {
        self.first + self.batches.len() as u32
    }

    pub fn push(&mut self, target: FunctionTarget, signature: Signature, body: Body) {
        let batch = &mut self.batches[(target.index - self.first) as usize];
        debug_assert_eq!(target.arm.map(usize::from), Some(batch.bodies.len()));
        batch.signature.get_or_insert(signature);
        batch.bodies.push(body);
    }

    pub(super) fn push_literal(
        &mut self,
        target: FunctionTarget,
        data: super::TextData,
        new_pool: impl FnOnce() -> LiteralPool,
    ) {
        let batch = &mut self.batches[(target.index - self.first) as usize];
        let pool = batch.literals.get_or_insert_with(new_pool);
        debug_assert_eq!(target.arm.map(usize::from), Some(pool.entries.len()));
        pool.entries.push(data);
    }

    pub fn emit(
        self,
        emission: Emission<'_>,
        identity: &mut identity::Layout,
        types: &mut FunctionTypes,
        functions: &mut FunctionSection,
        code: &mut CodeSection,
    ) {
        for batch in self.batches {
            if let Some(pool) = batch.literals {
                debug_assert_eq!(pool.entries.len(), usize::from(batch.arms));
                functions.function(types.signature(&Signature {
                    params: vec![Value::Int],
                    result: Some(Value::Ref(pool.string)),
                }));
                code.function(&pool.body().emit(emission, identity).0);
                continue;
            }
            debug_assert_eq!(batch.bodies.len(), usize::from(batch.arms));
            let signature = batch.signature.expect("nonempty function batch");
            let selector = (signature.params.len() - 1) as u32;
            let result = signature.result.map(Value::wasm);
            functions.function(types.signature(&signature));
            code.function(&Body::emit_batch(
                batch.bodies,
                selector,
                result,
                emission,
                identity,
            ));
        }
    }
}

//! Mutable map reduction through the supplied Map and mapping functions.

use super::*;
use crate::wasm::bytecode::concat;

pub(super) const UNIQUE: &str =
    "(Ljava/util/function/Function;Ljava/util/function/Function;)Ljava/util/stream/Collector;";
pub(super) const MERGING: &str = "(Ljava/util/function/Function;Ljava/util/function/Function;Ljava/util/function/BinaryOperator;)Ljava/util/stream/Collector;";
pub(super) const CUSTOM_MAP: &str = "(Ljava/util/function/Function;Ljava/util/function/Function;Ljava/util/function/BinaryOperator;Ljava/util/function/Supplier;)Ljava/util/stream/Collector;";

const MAP: &str = "java/util/Map";
const PUT_IF_ABSENT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
pub(super) const MERGE: &str =
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Callback {
    Accumulate { unique: bool },
    ConcurrentSupply,
    CombineUnique,
    RejectDuplicate,
}

pub(super) fn factory<R: Read + Seek>(
    parameters: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    components(parameters, GroupMapSupplier, linker, code);
    identity_finish(linker, code)
}

pub(super) fn concurrent_factory<R: Read + Seek>(
    parameters: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Both paths dispatch merge/putIfAbsent on the supplied map itself, so
    // ConcurrentMap implementations retain their own atomic update semantics.
    components(parameters, ConcurrentMapSupplier, linker, code);
    code.push(W::StructNewDefault(instance(IdentityFinisher, linker)));
    concurrent_finish(parameters, None, linker, code)?;
    Ok(vec![PAYLOAD])
}

pub(super) fn concurrent_finish<R: Read + Seek>(
    flags: u32,
    identity: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    new_collection(collections::Class::LinkedHashSet, flags, linker, code)?;
    let add = call("java/util/Set", "add", "(Ljava/lang/Object;)Z", linker)?;
    for flag in CHARACTERISTICS {
        let conditional = identity.filter(|_| *flag == IDENTITY_FINISH);
        if let Some(local) = conditional {
            code.extend([W::LocalGet(local), W::If(BlockType::Empty)]);
        }
        code.push(W::LocalGet(flags));
        characteristic(flag, linker, code);
        code.extend([W::Call(add), W::Drop]);
        if conditional.is_some() {
            code.push(W::End);
        }
    }
    finish_factory(flags, linker, code)
}

pub(super) fn components<R: Read + Seek>(
    parameters: u32,
    supplier: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let unique = parameters == 2 && linker.classes.target_release() > 8;
    code.push(if parameters == 4 {
        W::LocalGet(3)
    } else {
        W::StructNewDefault(instance(supplier, linker))
    });
    code.extend([W::LocalGet(0), W::LocalGet(1)]);
    if unique {
        code.extend([
            W::StructNew(instance(UniqueMapAccumulator, linker)),
            W::StructNewDefault(instance(UniqueMapCombiner, linker)),
        ]);
    } else {
        let merger = if parameters == 2 {
            W::StructNewDefault(instance(DuplicateMapValueMerger, linker))
        } else {
            W::LocalGet(2)
        };
        code.extend([
            merger.clone(),
            W::StructNew(instance(MergingMapAccumulator, linker)),
            merger,
            W::StructNew(instance(GroupCombiner, linker)),
        ]);
    }
}

impl Callback {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::ConcurrentSupply => {
                new_collection(collections::Class::ConcurrentHashMap, 1, linker, code)?;
                code.push(W::LocalGet(1));
                Ok(vec![PAYLOAD])
            }
            Self::Accumulate { unique } => accumulate(unique, linker, code),
            Self::CombineUnique => {
                let mut locals = grouping::combine_entries(linker, code, |linker, code| {
                    insert_unique(5, 6, 7, linker, code)
                })?;
                locals.extend([PAYLOAD; 3]);
                Ok(locals)
            }
            Self::RejectDuplicate => {
                code.push(W::Call(concat::word("Duplicate key ", linker)));
                concat::object_string(1, linker, code)?;
                code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(1)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalStateException),
                    W::LocalGet(1),
                    code,
                );
                Ok(vec![])
            }
        }
    }
}

fn accumulate<R: Read + Seek>(
    unique: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 3;
    const VALUE: u32 = 4;
    const PREVIOUS: u32 = 5;
    let map = linker.classes.load(MAP)?;
    let class = instance(
        if unique {
            UniqueMapAccumulator
        } else {
            MergingMapAccumulator
        },
        linker,
    );
    code.push(W::LocalGet(1));
    linker.checked_cast(map, KEY, code);
    let apply = call(FUNCTION, "apply", APPLY, linker)?;
    for mapper in 0..=1 {
        code.extend(field(class, 0, mapper));
        code.push(W::LocalSet(KEY));
        nonnull(KEY, linker, code);
        code.extend([W::LocalGet(KEY), W::LocalGet(2), W::Call(apply)]);
    }
    if unique {
        insert_unique(KEY, VALUE, PREVIOUS, linker, code)?;
        Ok(vec![PAYLOAD; 3])
    } else {
        code.extend(field(class, 0, 2));
        code.extend([W::Call(call(MAP, "merge", MERGE, linker)?), W::Drop]);
        Ok(vec![PAYLOAD])
    }
}

fn insert_unique<R: Read + Seek>(
    key: u32,
    value: u32,
    previous: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalSet(value), W::LocalSet(key)]);
    nonnull(value, linker, code);
    code.extend([
        W::LocalGet(key),
        W::LocalGet(value),
        W::Call(call(MAP, "putIfAbsent", PUT_IF_ABSENT, linker)?),
        W::LocalTee(previous),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("Duplicate key ", linker)),
    ]);
    concat::object_string(key, linker, code)?;
    code.push(W::Call(concat::word(" (attempted merging values ", linker)));
    concat::object_string(previous, linker, code)?;
    code.push(W::Call(concat::word(" and ", linker)));
    concat::object_string(value, linker, code)?;
    code.extend([
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(7)),
        W::LocalSet(previous),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::LocalGet(previous),
        code,
    );
    code.push(W::End);
    Ok(())
}

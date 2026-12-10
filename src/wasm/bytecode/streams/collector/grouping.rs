//! Grouped mutable reduction through the supplied Map and downstream Collector.

use super::*;
use crate::wasm::bytecode::concat;

const MAP: &str = "java/util/Map";
const ENTRY: &str = "java/util/Map$Entry";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Callback {
    Supply,
    Container,
    Accumulate,
    Combine,
    Finish,
    FinishValue,
}

pub(super) fn factory<R: Read + Seek>(
    parameters: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if parameters < 3 {
        code.extend([
            W::LocalGet(0),
            W::StructNewDefault(instance(GroupMapSupplier, linker)),
            if parameters == 1 {
                W::Call(static_method(
                    Collectors.name(),
                    "toList",
                    COLLECTOR,
                    linker,
                )?)
            } else {
                W::LocalGet(1)
            },
            W::Call(static_method(
                Collectors.name(),
                "groupingBy",
                GROUP_FACTORY,
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }

    const DOWNSTREAM: u32 = 2;
    const IDENTITY: u32 = 3;
    const FLAGS: u32 = 4;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::LocalGet(DOWNSTREAM),
        W::Call(call(Collector.name(), "supplier", SUPPLY, linker)?),
        W::StructNew(instance(GroupContainerFactory, linker)),
        W::LocalGet(DOWNSTREAM),
        W::Call(call(Collector.name(), "accumulator", ACCUMULATE, linker)?),
        W::StructNew(instance(GroupAccumulator, linker)),
        W::LocalGet(DOWNSTREAM),
        W::Call(call(Collector.name(), "combiner", COMBINE, linker)?),
        W::StructNew(instance(GroupCombiner, linker)),
        W::LocalGet(DOWNSTREAM),
        W::Call(call(Collector.name(), "characteristics", CHAR_SET, linker)?),
    ]);
    characteristic(IDENTITY_FINISH, linker, code);
    code.extend([
        W::Call(call(
            "java/util/Set",
            "contains",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::LocalTee(IDENTITY),
        W::If(BlockType::Result(PAYLOAD)),
        W::StructNewDefault(instance(IdentityFinisher, linker)),
        W::Else,
        W::LocalGet(DOWNSTREAM),
        W::Call(call(Collector.name(), "finisher", FINISH, linker)?),
        W::StructNew(instance(GroupValueFinisher, linker)),
        W::StructNew(instance(GroupFinisher, linker)),
        W::End,
        W::LocalGet(IDENTITY),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    new_collection(collections::Class::HashSet, FLAGS, linker, code)?;
    code.push(W::LocalGet(FLAGS));
    characteristic(IDENTITY_FINISH, linker, code);
    code.extend([
        W::Call(call(
            "java/util/Set",
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::Drop,
        W::LocalGet(FLAGS),
    ]);
    unmodifiable_set(linker, code)?;
    code.extend([
        W::Else,
        W::Call(empty_set(linker)?),
        W::End,
        W::StructNew(instance(CollectorImpl, linker)),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

impl Callback {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Supply => {
                new_collection(collections::Class::HashMap, 1, linker, code)?;
                code.push(W::LocalGet(1));
                Ok(vec![PAYLOAD])
            }
            Self::Container => {
                code.extend(field(instance(GroupContainerFactory, linker), 0, 0));
                code.push(W::Call(call(SUPPLIER, "get", OBJECT, linker)?));
                Ok(vec![])
            }
            Self::Accumulate => accumulate(linker, code),
            Self::Combine => combine(linker, code),
            Self::Finish => {
                let map = linker.classes.load(MAP)?;
                code.push(W::LocalGet(1));
                linker.checked_cast(map, 2, code);
                code.extend(field(instance(GroupFinisher, linker), 0, 0));
                code.extend([
                    W::Call(call(
                        MAP,
                        "replaceAll",
                        "(Ljava/util/function/BiFunction;)V",
                        linker,
                    )?),
                    W::LocalGet(1),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::FinishValue => {
                code.extend(field(instance(GroupValueFinisher, linker), 0, 0));
                code.extend([
                    W::LocalGet(2),
                    W::Call(call(FUNCTION, "apply", APPLY, linker)?),
                ]);
                Ok(vec![])
            }
        }
    }
}

fn accumulate<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 3;
    let class = instance(GroupAccumulator, linker);
    let map = linker.classes.load(MAP)?;
    code.push(W::LocalGet(1));
    linker.checked_cast(map, KEY, code);
    code.push(W::LocalSet(1));
    code.extend(field(class, 0, 0));
    code.extend([
        W::LocalGet(2),
        W::Call(call(FUNCTION, "apply", APPLY, linker)?),
        W::LocalTee(KEY),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("element cannot be mapped to a null key", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
    code.extend(field(class, 0, 2));
    code.extend([W::LocalGet(1), W::LocalGet(KEY)]);
    code.extend(field(class, 0, 1));
    let compute = call(
        MAP,
        "computeIfAbsent",
        "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::Call(compute),
        W::LocalGet(2),
        W::Call(call(BI_CONSUMER, "accept", ACCEPT_TWO, linker)?),
    ]);
    Ok(vec![PAYLOAD])
}

fn combine<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    combine_entries(linker, code, |linker, code| {
        code.extend(field(instance(GroupCombiner, linker), 0, 0));
        code.extend([
            W::Call(call(MAP, "merge", super::to_map::MERGE, linker)?),
            W::Drop,
        ]);
        Ok(())
    })
}

pub(super) fn combine_entries<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    insert: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<Vec<ValType>> {
    const ITERATOR_LOCAL: u32 = 3;
    const ENTRY_LOCAL: u32 = 4;
    let map = linker.classes.load(MAP)?;
    let entry = linker.classes.load(ENTRY)?;
    for local in [1, 2] {
        code.push(W::LocalGet(local));
        linker.checked_cast(map, ENTRY_LOCAL, code);
        code.push(W::LocalSet(local));
    }
    code.extend([
        W::LocalGet(2),
        W::Call(call(MAP, "entrySet", CHAR_SET, linker)?),
        W::Call(call("java/util/Set", "iterator", ITERATOR, linker)?),
        W::LocalSet(ITERATOR_LOCAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR_LOCAL),
        W::Call(call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR_LOCAL),
        W::Call(call(ITER, "next", OBJECT, linker)?),
    ]);
    linker.checked_cast(entry, ENTRY_LOCAL, code);
    code.extend([
        W::LocalSet(ENTRY_LOCAL),
        W::LocalGet(1),
        W::LocalGet(ENTRY_LOCAL),
        W::Call(call(ENTRY, "getKey", OBJECT, linker)?),
        W::LocalGet(ENTRY_LOCAL),
        W::Call(call(ENTRY, "getValue", OBJECT, linker)?),
    ]);
    insert(linker, code)?;
    code.extend([W::Br(0), W::End, W::End, W::LocalGet(1)]);
    Ok(vec![PAYLOAD; 2])
}

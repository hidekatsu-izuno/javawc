//! Bulk operations share the weakly consistent table traversal. A single
//! execution lane uses one task even when the requested threshold is small.
use super::*;
use crate::wasm::bytecode::{
    documents::virtual_call,
    sam::{BI_CONSUMER, BI_FUNCTION, CONSUMER, FUNCTION, Sam},
};

const FOR_EACH: &str = "(JLjava/util/function/Consumer;)V";
const TRANSFORM: &str = "(JLjava/util/function/Function;Ljava/util/function/Consumer;)V";
const SEARCH: &str = "(JLjava/util/function/Function;)Ljava/lang/Object;";
const REDUCE: &str = "(JLjava/util/function/BiFunction;)Ljava/lang/Object;";
const MAP_REDUCE: &str =
    "(JLjava/util/function/Function;Ljava/util/function/BiFunction;)Ljava/lang/Object;";
const TO_INT: &str =
    "(JLjava/util/function/ToIntFunction;ILjava/util/function/IntBinaryOperator;)I";
const TO_LONG: &str =
    "(JLjava/util/function/ToLongFunction;JLjava/util/function/LongBinaryOperator;)J";
const TO_DOUBLE: &str =
    "(JLjava/util/function/ToDoubleFunction;DLjava/util/function/DoubleBinaryOperator;)D";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Operation {
    projection: Option<Projection>,
    action: Action,
}
#[derive(Clone, Copy)]
enum Action {
    ForEach(bool),
    Search,
    Reduce(bool),
    Primitive(ValType),
}

impl Operation {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ConcurrentHashMap, "forEach", "(JLjava/util/function/BiConsumer;)V") => Self::new(name, Action::ForEach(false)),
        (ConcurrentHashMap, "forEach", "(JLjava/util/function/BiFunction;Ljava/util/function/Consumer;)V") => Self::new(name, Action::ForEach(true)),
        (ConcurrentHashMap, "search", REDUCE) => Self::new(name, Action::Search),
        (ConcurrentHashMap, "reduce", "(JLjava/util/function/BiFunction;Ljava/util/function/BiFunction;)Ljava/lang/Object;") => Self::new(name, Action::Reduce(true)),
        (ConcurrentHashMap, "forEachKey" | "forEachValue" | "forEachEntry", FOR_EACH) => Self::new(name, Action::ForEach(false)),
        (ConcurrentHashMap, "forEachKey" | "forEachValue" | "forEachEntry", TRANSFORM) => Self::new(name, Action::ForEach(true)),
        (ConcurrentHashMap, "searchKeys" | "searchValues" | "searchEntries", SEARCH) => Self::new(name, Action::Search),
        (ConcurrentHashMap, "reduceKeys" | "reduceValues", REDUCE) => Self::new(name, Action::Reduce(false)),
        (ConcurrentHashMap, "reduceEntries", "(JLjava/util/function/BiFunction;)Ljava/util/Map$Entry;") => Self::new(name, Action::Reduce(false)),
        (ConcurrentHashMap, "reduceKeys" | "reduceValues" | "reduceEntries", MAP_REDUCE) => Self::new(name, Action::Reduce(true)),
        (ConcurrentHashMap, "reduceToInt", "(JLjava/util/function/ToIntBiFunction;ILjava/util/function/IntBinaryOperator;)I") => Self::new(name, Action::Primitive(ValType::I32)),
        (ConcurrentHashMap, "reduceToLong", "(JLjava/util/function/ToLongBiFunction;JLjava/util/function/LongBinaryOperator;)J") => Self::new(name, Action::Primitive(ValType::I64)),
        (ConcurrentHashMap, "reduceToDouble", "(JLjava/util/function/ToDoubleBiFunction;DLjava/util/function/DoubleBinaryOperator;)D") => Self::new(name, Action::Primitive(ValType::F64)),
        (ConcurrentHashMap, "reduceKeysToInt" | "reduceValuesToInt" | "reduceEntriesToInt", TO_INT) => Self::new(name, Action::Primitive(ValType::I32)),
        (ConcurrentHashMap, "reduceKeysToLong" | "reduceValuesToLong" | "reduceEntriesToLong", TO_LONG) => Self::new(name, Action::Primitive(ValType::I64)),
        (ConcurrentHashMap, "reduceKeysToDouble" | "reduceValuesToDouble" | "reduceEntriesToDouble", TO_DOUBLE) => Self::new(name, Action::Primitive(ValType::F64)),
    }

    fn new(name: &str, action: Action) -> Self {
        let projection = if name.contains("Key") {
            Some(Projection::Key)
        } else if name.contains("Value") {
            Some(Projection::Value)
        } else if name.contains("Entr") {
            Some(Projection::Entry)
        } else {
            None
        };
        Self { projection, action }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const FUNCTION_ARG: u32 = 2;
        const BASIS: u32 = 3;
        let iterator = match self.action {
            Action::Primitive(_) => 5,
            Action::Reduce(true) | Action::ForEach(true) => 4,
            _ => 3,
        };
        let callback = iterator - 1;
        let node = iterator + 1;
        let buckets = node + 1;
        let item = buckets + 1;
        let result = item + 1;
        nonnull(FUNCTION_ARG, linker, code);
        if callback != FUNCTION_ARG {
            nonnull(callback, linker, code);
        }
        let traversal = traverser::new(0, Projection::Entry, iterator, linker, code)?;
        let node_class = linker
            .classes
            .load_builtin(Builtin::Collections(ConcurrentNode));
        let input = |code: &mut Vec<W<'static>>| match self.projection {
            Some(Projection::Entry) => code.push(W::LocalGet(node)),
            Some(Projection::Key) => read(node_class, NODE_KEY, node, code),
            Some(Projection::Value) => read(node_class, NODE_VALUE, node, code),
            None => {
                read(node_class, NODE_KEY, node, code);
                read(node_class, NODE_VALUE, node, code);
            }
        };
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        traverser::next_node(traversal, iterator, node, buckets, linker, code)?;
        code.extend([W::LocalGet(node), W::RefIsNull, W::BrIf(1)]);
        let pair = self.projection.is_none();
        match self.action {
            Action::Primitive(ty) => {
                let kind = match ty {
                    ValType::I32 => "Int",
                    ValType::I64 => "Long",
                    ValType::F64 => "Double",
                    _ => unreachable!(),
                };
                let bi = if pair { "Bi" } else { "" };
                let transform =
                    Sam::by_name(&format!("java/util/function/To{kind}{bi}Function")).unwrap();
                let reducer =
                    Sam::by_name(&format!("java/util/function/{kind}BinaryOperator")).unwrap();
                code.extend([
                    W::LocalGet(callback),
                    W::LocalGet(BASIS),
                    W::LocalGet(FUNCTION_ARG),
                ]);
                input(code);
                code.extend([
                    W::Call(call(transform, linker)?),
                    W::Call(call(reducer, linker)?),
                    W::LocalSet(BASIS),
                ]);
            }
            Action::ForEach(false) => {
                code.push(W::LocalGet(callback));
                input(code);
                code.push(W::Call(call(
                    if pair { BI_CONSUMER } else { CONSUMER },
                    linker,
                )?));
            }
            _ => {
                let transform = !matches!(self.action, Action::Reduce(false));
                if transform {
                    code.push(W::LocalGet(FUNCTION_ARG));
                }
                input(code);
                if transform {
                    code.push(W::Call(call(
                        if pair { BI_FUNCTION } else { FUNCTION },
                        linker,
                    )?));
                }
                code.extend([W::LocalTee(item), W::RefIsNull, W::BrIf(0)]);
                match self.action {
                    Action::Search => code.extend([W::LocalGet(item), W::Return]),
                    Action::ForEach(true) => code.extend([
                        W::LocalGet(callback),
                        W::LocalGet(item),
                        W::Call(call(CONSUMER, linker)?),
                    ]),
                    Action::Reduce(_) => code.extend([
                        W::LocalGet(result),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(item),
                        W::Else,
                        W::LocalGet(callback),
                        W::LocalGet(result),
                        W::LocalGet(item),
                        W::Call(call(BI_FUNCTION, linker)?),
                        W::End,
                        W::LocalSet(result),
                    ]),
                    _ => unreachable!(),
                }
            }
        }
        code.extend([W::Br(0), W::End, W::End]);
        match self.action {
            Action::Search | Action::Reduce(_) => code.push(W::LocalGet(result)),
            Action::Primitive(_) => code.push(W::LocalGet(BASIS)),
            Action::ForEach(_) => {}
        }
        Ok(vec![PAYLOAD; 5])
    }
}

fn call<R: Read + Seek>(sam: Sam, linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)
}

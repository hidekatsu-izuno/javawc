//! JSON-P collectors use the same builders as direct JSON-P calls.
use super::*;
use crate::wasm::bytecode::{concat, documents};

const ARRAY: &str = "jakarta/json/JsonArrayBuilder";
const OBJECT_BUILDER: &str = "jakarta/json/JsonObjectBuilder";
const MAP: &str = "java/util/Map";
const ADD: &str = "(Ljava/lang/String;Ljakarta/json/JsonValue;)Ljakarta/json/JsonObjectBuilder;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Factory {
    Array,
    Entries,
    Mapped,
    Group(bool),
}

impl Factory {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (supplier, accumulator, combiner, finish) = match self {
            Self::Array => (
                JsonArraySupplier,
                JsonArrayAccumulator,
                JsonArrayCombiner,
                JsonArrayFinish,
            ),
            Self::Entries => (
                JsonObjectSupplier,
                JsonEntryAccumulator,
                JsonObjectCombiner,
                JsonObjectFinish,
            ),
            Self::Mapped => (
                JsonObjectSupplier,
                JsonMappedAccumulator,
                JsonObjectCombiner,
                JsonObjectFinish,
            ),
            Self::Group(false) => (
                GroupMapSupplier,
                JsonGroupAccumulator,
                JsonGroupCombiner,
                JsonGroupFinish,
            ),
            Self::Group(true) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_method(
                        JsonCollectors.name(),
                        "toJsonArray",
                        COLLECTOR,
                        linker,
                    )?),
                    W::Call(static_method(
                        JsonCollectors.name(),
                        "groupingBy",
                        GROUP_DOWNSTREAM,
                        linker,
                    )?),
                ]);
                return Ok(vec![]);
            }
        };
        let unordered = matches!(self, Self::Mapped | Self::Group(_));
        code.push(W::StructNewDefault(instance(supplier, linker)));
        if unordered {
            code.extend([W::LocalGet(0), W::LocalGet(1)]);
        }
        code.extend([
            W::StructNew(instance(accumulator, linker)),
            W::StructNewDefault(instance(combiner, linker)),
        ]);
        if matches!(self, Self::Group(_)) {
            code.push(W::LocalGet(1));
        }
        code.push(W::StructNew(instance(finish, linker)));
        if unordered {
            characteristic("UNORDERED", linker, code);
            code.push(W::Call(static_method(
                "java/util/Collections",
                "singleton",
                "(Ljava/lang/Object;)Ljava/util/Set;",
                linker,
            )?));
        } else {
            code.push(W::Call(empty_set(linker)?));
        }
        code.push(W::StructNew(instance(CollectorImpl, linker)));
        Ok(vec![])
    }
}

pub(super) fn callback<R: Read + Seek>(
    class: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = instance(class, linker);
    let object_supplier = |linker: &mut Linker<R>| {
        static_method(
            "jakarta/json/Json",
            "createObjectBuilder",
            "()Ljakarta/json/JsonObjectBuilder;",
            linker,
        )
    };
    match class {
        JsonArraySupplier => code.push(W::Call(static_method(
            "jakarta/json/Json",
            "createArrayBuilder",
            "()Ljakarta/json/JsonArrayBuilder;",
            linker,
        )?)),
        JsonObjectSupplier => code.push(W::Call(object_supplier(linker)?)),
        JsonArrayAccumulator => code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(call(
                ARRAY,
                "add",
                "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonArrayBuilder;",
                linker,
            )?),
            W::Drop,
        ]),
        JsonEntryAccumulator | JsonMappedAccumulator => {
            code.push(W::LocalGet(1));
            for (slot, getter) in [(0, "getKey"), (1, "getValue")] {
                if class == JsonMappedAccumulator {
                    code.extend(field(ty, 0, slot));
                    code.extend([
                        W::LocalGet(2),
                        W::Call(call(FUNCTION, "apply", APPLY, linker)?),
                    ]);
                } else {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(call("java/util/Map$Entry", getter, OBJECT, linker)?),
                    ]);
                }
            }
            code.extend([W::Call(call(OBJECT_BUILDER, "add", ADD, linker)?), W::Drop]);
        }
        JsonArrayCombiner | JsonObjectCombiner => {
            let builder = if class == JsonArrayCombiner {
                ARRAY
            } else {
                OBJECT_BUILDER
            };
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(call(
                    builder,
                    "addAll",
                    &format!("(L{builder};)L{builder};"),
                    linker,
                )?),
            ]);
        }
        JsonArrayFinish => code.extend([
            W::LocalGet(1),
            W::Call(call(ARRAY, "build", "()Ljakarta/json/JsonArray;", linker)?),
        ]),
        JsonObjectFinish => code.extend([
            W::LocalGet(1),
            W::Call(call(
                OBJECT_BUILDER,
                "build",
                "()Ljakarta/json/JsonObject;",
                linker,
            )?),
        ]),
        JsonGroupAccumulator => {
            const KEY: u32 = 3;
            code.extend(field(ty, 0, 0));
            code.extend([
                W::LocalGet(2),
                W::Call(call(FUNCTION, "apply", APPLY, linker)?),
                W::LocalTee(KEY),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            let message = concat::word("element cannot be mapped to a null key", linker);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::Document(documents::Class::JsonError)),
                W::Call(message),
                code,
            );
            code.extend([W::End, W::LocalGet(1), W::LocalGet(KEY)]);
            code.extend(field(ty, 0, 1));
            code.extend([
                W::Call(call(Collector.name(), "supplier", SUPPLY, linker)?),
                W::StructNew(instance(GroupContainerFactory, linker)),
                W::Call(call(
                    MAP,
                    "computeIfAbsent",
                    "(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;",
                    linker,
                )?),
                W::LocalSet(4),
            ]);
            code.extend(field(ty, 0, 1));
            code.extend([
                W::Call(call(Collector.name(), "accumulator", ACCUMULATE, linker)?),
                W::LocalGet(4),
                W::LocalGet(2),
                W::Call(call(BI_CONSUMER, "accept", ACCEPT_TWO, linker)?),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        // JSON-P combines maps with putAll, including replacement of overlapping keys.
        JsonGroupCombiner => code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(call(MAP, "putAll", "(Ljava/util/Map;)V", linker)?),
            W::LocalGet(1),
        ]),
        JsonGroupFinish => {
            code.extend([
                W::Call(object_supplier(linker)?),
                W::LocalSet(2),
                W::LocalGet(1),
                W::LocalGet(2),
            ]);
            code.extend(field(ty, 0, 0));
            code.extend([
                W::StructNew(instance(JsonGroupEntry, linker)),
                W::Call(call(
                    MAP,
                    "forEach",
                    "(Ljava/util/function/BiConsumer;)V",
                    linker,
                )?),
                W::LocalGet(2),
                W::Call(call(
                    OBJECT_BUILDER,
                    "build",
                    "()Ljakarta/json/JsonObject;",
                    linker,
                )?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        JsonGroupEntry => {
            code.extend(field(ty, 0, 0));
            code.push(W::LocalGet(1));
            code.extend(field(ty, 0, 1));
            code.extend([
                W::Call(call(Collector.name(), "finisher", FINISH, linker)?),
                W::LocalGet(2),
                W::Call(call(FUNCTION, "apply", APPLY, linker)?),
                W::Call(call(OBJECT_BUILDER, "add", ADD, linker)?),
                W::Drop,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

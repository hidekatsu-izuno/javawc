//! Binary partitions always allocate both downstream containers, even for empty input.
use super::*;

const MAP: &str = "java/util/Map";
pub(super) const DOWNSTREAM: &str =
    "(Ljava/util/function/Predicate;Ljava/util/stream/Collector;)Ljava/util/stream/Collector;";

pub(super) fn factory<R: Read + Seek>(
    downstream: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !downstream {
        code.extend([
            W::LocalGet(0),
            W::Call(static_method(
                Collectors.name(),
                "toList",
                COLLECTOR,
                linker,
            )?),
            W::Call(static_method(
                Collectors.name(),
                "partitioningBy",
                DOWNSTREAM,
                linker,
            )?),
        ]);
        return Ok(vec![]);
    }
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(Collector.name(), "accumulator", ACCUMULATE, linker)?),
        W::StructNew(instance(PartitionAccumulator, linker)),
        W::LocalSet(2),
        W::LocalGet(1),
        W::Call(call(Collector.name(), "combiner", COMBINE, linker)?),
        W::StructNew(instance(PartitionCombiner, linker)),
        W::LocalSet(3),
        W::LocalGet(1),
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
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    let callbacks = [
        W::LocalGet(1),
        W::StructNew(instance(PartitionSupplier, linker)),
        W::LocalGet(2),
        W::LocalGet(3),
    ];
    code.extend(callbacks.clone());
    identity_finish(linker, code)?;
    code.push(W::Else);
    code.extend(callbacks);
    code.extend([
        W::LocalGet(1),
        W::StructNew(instance(PartitionFinisher, linker)),
        W::Call(empty_set(linker)?),
        W::StructNew(instance(CollectorImpl, linker)),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(callback, linker);
    let boxed = static_method(
        "java/lang/Boolean",
        "valueOf",
        "(Z)Ljava/lang/Boolean;",
        linker,
    )?;
    let get = call(MAP, "get", APPLY, linker)?;
    if callback == PartitionAccumulator {
        code.extend(field(class, 0, 0));
        code.push(W::LocalSet(3));
        nonnull(3, linker, code);
        code.extend(field(class, 0, 1));
        code.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            W::LocalGet(2),
            W::Call(call(PREDICATE, "test", "(Ljava/lang/Object;)Z", linker)?),
            W::Call(boxed),
            W::Call(get),
            W::LocalGet(2),
            W::Call(call(BI_CONSUMER, "accept", ACCEPT_TWO, linker)?),
        ]);
        return Ok(vec![PAYLOAD]);
    }

    let first = match callback {
        PartitionSupplier => 1,
        PartitionCombiner => 3,
        PartitionFinisher => 2,
        _ => unreachable!(),
    };
    // OpenJDK invokes callbacks for true first, but iterates the map false first.
    for key in [1, 0] {
        code.extend(field(class, 0, 0));
        match callback {
            PartitionSupplier => {
                code.extend([
                    W::Call(call(Collector.name(), "supplier", SUPPLY, linker)?),
                    W::Call(call(SUPPLIER, "get", OBJECT, linker)?),
                ]);
            }
            PartitionCombiner => {
                for local in [1, 2] {
                    code.extend([
                        W::LocalGet(local),
                        W::I32Const(key),
                        W::Call(boxed),
                        W::Call(get),
                    ]);
                }
                code.push(W::Call(call(
                    "java/util/function/BinaryOperator",
                    "apply",
                    APPLY_TWO,
                    linker,
                )?));
            }
            PartitionFinisher => {
                code.extend([
                    W::Call(call(Collector.name(), "finisher", FINISH, linker)?),
                    W::LocalGet(1),
                    W::I32Const(key),
                    W::Call(boxed),
                    W::Call(get),
                    W::Call(call(FUNCTION, "apply", APPLY, linker)?),
                ]);
            }
            _ => unreachable!(),
        }
        code.push(W::LocalSet(first + key as u32));
    }
    code.extend([
        W::LocalGet(first),
        W::LocalGet(first + 1),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(
            linker.builtin_instance(Builtin::Collections(collections::Class::CollectorPartition)),
        ),
    ]);
    Ok(vec![PAYLOAD; 2])
}

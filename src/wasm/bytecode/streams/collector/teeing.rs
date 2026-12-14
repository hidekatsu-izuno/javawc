//! Fan each element out to two independently accumulated downstream collectors.
use super::*;
use crate::wasm::bytecode::concat;

pub(super) fn factory<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let require = static_method(
        "java/util/Objects",
        "requireNonNull",
        "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;",
        linker,
    )?;
    for (i, name) in ["downstream1", "downstream2", "merger"].iter().enumerate() {
        code.extend([
            W::LocalGet(i as u32),
            W::Call(concat::word(name, linker)),
            W::Call(require),
            W::Drop,
        ]);
    }
    // Capture callbacks once at construction, in downstream order.
    for (class, name, descriptor) in [
        (TeeSupplier, "supplier", SUPPLY),
        (TeeAccumulator, "accumulator", ACCUMULATE),
        (TeeCombiner, "combiner", COMBINE),
        (TeeFinisher, "finisher", FINISH),
    ] {
        let get = call(Collector.name(), name, descriptor, linker)?;
        for i in 0..2 {
            let label = format!("downstream{} {name}", i + 1);
            code.extend([
                W::LocalGet(i),
                W::Call(get),
                W::Call(concat::word(&label, linker)),
                W::Call(require),
            ]);
        }
        if class == TeeFinisher {
            code.push(W::LocalGet(2));
        }
        code.push(W::StructNew(instance(class, linker)));
    }

    const LEFT: u32 = 3;
    const RIGHT: u32 = 4;
    const FLAGS: u32 = 5;
    let flags = call(Collector.name(), "characteristics", CHAR_SET, linker)?;
    for (source, local) in [(0, LEFT), (1, RIGHT)] {
        code.extend([W::LocalGet(source), W::Call(flags), W::LocalSet(local)]);
    }
    nonnull(LEFT, linker, code);
    nonnull(RIGHT, linker, code);
    new_collection(collections::Class::LinkedHashSet, FLAGS, linker, code)?;
    let contains = call("java/util/Set", "contains", "(Ljava/lang/Object;)Z", linker)?;
    let add = call("java/util/Set", "add", "(Ljava/lang/Object;)Z", linker)?;
    // IDENTITY_FINISH never applies because the merger must run.
    for flag in ["CONCURRENT", "UNORDERED"] {
        for local in [LEFT, RIGHT] {
            code.push(W::LocalGet(local));
            characteristic(flag, linker, code);
            code.extend([W::Call(contains), W::If(BlockType::Empty)]);
        }
        code.push(W::LocalGet(FLAGS));
        characteristic(flag, linker, code);
        code.extend([W::Call(add), W::Drop, W::End, W::End]);
    }
    finish_factory(FLAGS, linker, code)?;
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(callback, linker);
    let pair = instance(TeeState, linker);
    if callback == TeeSupplier {
        let get = call(SUPPLIER, "get", OBJECT, linker)?;
        for slot in 0..2 {
            code.extend(field(class, 0, slot));
            code.push(W::Call(get));
        }
        code.push(W::StructNew(pair));
        return Ok(vec![]);
    }
    let scratch = if callback == TeeFinisher { 2 } else { 3 };
    for local in 1..=if callback == TeeCombiner { 2 } else { 1 } {
        nonnull(local, linker, code);
        code.push(W::LocalGet(local));
        linker.checked_cast(pair, scratch, code);
        code.push(W::Drop);
    }
    if callback == TeeFinisher {
        code.extend(field(class, 0, 2));
    }
    for slot in 0..2 {
        if callback == TeeCombiner {
            code.extend([W::LocalGet(1), cast(pair)]);
        }
        code.extend(field(class, 0, slot));
        code.extend(field(pair, 1, slot));
        match callback {
            TeeAccumulator => code.extend([
                W::LocalGet(2),
                W::Call(call(BI_CONSUMER, "accept", ACCEPT_TWO, linker)?),
            ]),
            TeeCombiner => {
                // A combiner may return a fresh container rather than mutate either input.
                code.extend(field(pair, 2, slot));
                code.extend([
                    W::Call(call(
                        "java/util/function/BinaryOperator",
                        "apply",
                        APPLY_TWO,
                        linker,
                    )?),
                    W::StructSet {
                        struct_type_index: pair,
                        field_index: slot,
                    },
                ]);
            }
            TeeFinisher => code.push(W::Call(call(FUNCTION, "apply", APPLY, linker)?)),
            _ => unreachable!(),
        }
    }
    match callback {
        TeeCombiner => code.push(W::LocalGet(1)),
        TeeFinisher => code.push(W::Call(call(BI_FUNCTION, "apply", APPLY_TWO, linker)?)),
        _ => {}
    }
    Ok(vec![PAYLOAD])
}

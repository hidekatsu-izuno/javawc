//! Summary collectors operate directly on the public Java statistics objects.
use super::*;
use crate::wasm::bytecode::joiner;

pub(super) fn factory<R: Read + Seek>(
    stats: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (supplier, accumulator, combiner) = match stats {
        IntSummaryStatistics => (IntStatsSupplier, IntStatsAccumulator, IntStatsCombiner),
        LongSummaryStatistics => (LongStatsSupplier, LongStatsAccumulator, LongStatsCombiner),
        DoubleSummaryStatistics => (
            DoubleStatsSupplier,
            DoubleStatsAccumulator,
            DoubleStatsCombiner,
        ),
        _ => unreachable!(),
    };
    code.extend([
        W::StructNewDefault(instance(supplier, linker)),
        W::LocalGet(0),
        W::StructNew(instance(accumulator, linker)),
        W::StructNewDefault(instance(combiner, linker)),
    ]);
    identity_finish(linker, code)
}

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (stats, mapper, method, result) = match callback {
        IntStatsSupplier | IntStatsAccumulator | IntStatsCombiner => (
            IntSummaryStatistics,
            "java/util/function/ToIntFunction",
            "applyAsInt",
            "I",
        ),
        LongStatsSupplier | LongStatsAccumulator | LongStatsCombiner => (
            LongSummaryStatistics,
            "java/util/function/ToLongFunction",
            "applyAsLong",
            "J",
        ),
        DoubleStatsSupplier | DoubleStatsAccumulator | DoubleStatsCombiner => (
            DoubleSummaryStatistics,
            "java/util/function/ToDoubleFunction",
            "applyAsDouble",
            "D",
        ),
        _ => unreachable!(),
    };
    if matches!(
        callback,
        IntStatsSupplier | LongStatsSupplier | DoubleStatsSupplier
    ) {
        joiner::create(Builtin::Streams(stats), "()V", [], 1, linker, code)?;
        code.push(W::LocalGet(1));
        return Ok(vec![PAYLOAD]);
    }
    let ty = instance(stats, linker);
    nonnull(1, linker, code);
    code.push(W::LocalGet(1));
    linker.checked_cast(ty, 3, code);
    if matches!(
        callback,
        IntStatsCombiner | LongStatsCombiner | DoubleStatsCombiner
    ) {
        nonnull(2, linker, code);
        code.push(W::LocalGet(2));
        linker.checked_cast(ty, 3, code);
        code.extend([
            W::Call(call(
                stats.name(),
                "combine",
                &format!("(L{};)V", stats.name()),
                linker,
            )?),
            W::LocalGet(1),
        ]);
    } else {
        code.extend(field(instance(callback, linker), 0, 0));
        code.push(W::LocalSet(3));
        nonnull(3, linker, code);
        code.extend([
            W::LocalGet(3),
            W::LocalGet(2),
            W::Call(call(
                mapper,
                method,
                &format!("(Ljava/lang/Object;){result}"),
                linker,
            )?),
            W::Call(call(
                stats.name(),
                "accept",
                &format!("({result})V"),
                linker,
            )?),
        ]);
    }
    Ok(vec![PAYLOAD])
}

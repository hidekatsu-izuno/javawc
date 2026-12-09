import java.util.LongSummaryStatistics;
import java.util.OptionalDouble;
import java.util.function.IntConsumer;
import java.util.stream.LongStream;

public class LongStreamStatisticsProbe {
    static class DoubledStatistics extends LongSummaryStatistics {
        @Override
        public void accept(long value) {
            super.accept(value * 2);
        }
    }

    private static void outcome(String action, Runnable run) {
        try {
            run.run();
            System.out.println(action + " accepted");
        } catch (RuntimeException failure) {
            System.out.println(action + " " + failure.getClass().getSimpleName());
        }
    }

    private static void summary(String name, LongSummaryStatistics stats) {
        System.out.println(name + " " + stats.getCount() + " " + stats.getSum() + " "
                + stats.getMin() + " " + stats.getMax() + " " + stats.getAverage());
    }

    public static void main(String[] args) {
        System.out.println("average " + LongStream.of(1, 2, 8).average() + " "
                + LongStream.empty().average()
                + " " + LongStream.of(Long.MAX_VALUE, Long.MAX_VALUE).average());
        summary("stream", LongStream.of(Long.MAX_VALUE, Long.MAX_VALUE, -1)
                .map(x -> x).summaryStatistics());
        summary("empty stream", LongStream.empty().summaryStatistics());
        summary("zero constructor", new LongSummaryStatistics(0, 90, -90, 42));
        var stats = new LongSummaryStatistics(2, -40, 14, -26);
        stats.accept(80);
        stats.combine(LongStream.of(-200, 3, 6).summaryStatistics());
        stats.combine(new LongSummaryStatistics());
        summary("combined", stats);
        System.out.println("text " + stats);
        stats.combine(stats);
        summary("self combine", stats);
        outcome("null combine", () -> stats.combine(null));
        summary("after null combine", stats);
        var doubled = new DoubledStatistics();
        ((IntConsumer) doubled).accept(-7);
        LongStream.of(9).forEach(doubled);
        summary("overridden accept", doubled);
        System.out.println("subclass text " + doubled);
        var overflow = new LongSummaryStatistics(Long.MAX_VALUE, 1, 2, Long.MAX_VALUE);
        overflow.accept(10L);
        summary("count overflow", overflow);
        outcome("negative count", () -> new LongSummaryStatistics(-1, 0, 0, 0));
        outcome("reversed extrema", () -> new LongSummaryStatistics(1, 5, 2, 9));

        var negativeZero = OptionalDouble.of(-0.0);
        var positiveZero = OptionalDouble.of(0.0);
        var nan = OptionalDouble.of(Double.longBitsToDouble(0x7ff8000000000123L));
        var negativeNan = OptionalDouble.of(Double.longBitsToDouble(0xfff8000000000456L));
        System.out.println("double identity " + negativeZero.equals(positiveZero) + " "
                + nan.equals(negativeNan) + " " + nan.hashCode() + " " + negativeNan.hashCode()
                + " " + negativeZero.hashCode() + " " + positiveZero.hashCode() + " " + negativeZero);
        var missing = OptionalDouble.empty();
        System.out.println("optional " + missing + " " + missing.isEmpty() + " "
                + nan.isPresent() + " " + missing.hashCode() + " " + missing.equals(nan));
        System.out.println("fallback " + missing.orElse(11.0) + " "
                + missing.orElseGet(() -> 4.25) + " " + negativeZero.orElseGet(null)
                + " " + negativeZero.orElseThrow());
        missing.ifPresent(null);
        missing.ifPresentOrElse(null, () -> System.out.println("empty callback"));
        negativeZero.ifPresentOrElse(value -> System.out.println("value callback " + value), null);
        outcome("empty getter", missing::getAsDouble);
        outcome("empty exception", missing::orElseThrow);
        outcome("supplier exception", () -> missing.orElseThrow(IllegalStateException::new));
        outcome("null supplied exception", () -> missing.orElseThrow(() -> null));
    }
}

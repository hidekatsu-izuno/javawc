import java.util.DoubleSummaryStatistics;
import java.util.IntSummaryStatistics;
import java.util.LongSummaryStatistics;
import java.util.Map;
import java.util.stream.Collector;
import java.util.stream.Stream;

import static java.util.stream.Collectors.*;

public class SummaryCollectorsProbe {
    static <A, R> R combined(Collector<Integer, A, R> collector) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, -3);
        collector.accumulator().accept(right, 5);
        collector.accumulator().accept(right, 7);
        A result = collector.combiner().apply(left, right);
        R finished = collector.finisher().apply(result);
        System.out.println((result == left) + "/" + (finished == result) + "/"
            + collector.characteristics().contains(Collector.Characteristics.IDENTITY_FINISH));
        return finished;
    }

    static void show(IntSummaryStatistics s) {
        System.out.println(s.getCount() + "/" + s.getMin() + "/" + s.getMax() + "/" + s.getSum() + "/" + s.getAverage());
    }

    static void show(LongSummaryStatistics s) {
        System.out.println(s.getCount() + "/" + s.getMin() + "/" + s.getMax() + "/" + s.getSum() + "/" + Double.doubleToLongBits(s.getAverage()));
    }

    static void show(DoubleSummaryStatistics s) {
        System.out.println(s.getCount() + "/" + Double.doubleToLongBits(s.getMin()) + "/" + Double.doubleToLongBits(s.getMax())
            + "/" + Double.doubleToLongBits(s.getSum()) + "/" + Double.doubleToLongBits(s.getAverage()));
    }

    public static void main(String[] args) {
        show(combined(summarizingInt(x -> 2 * x)));
        show(combined(summarizingLong(x -> 3000000000L * x)));
        show(combined(summarizingDouble(x -> 0.25 * x)));
        show(Stream.<Integer>empty().collect(summarizingInt(Integer::intValue)));
        show(Stream.<Long>empty().collect(summarizingLong(Long::longValue)));
        show(Stream.<Double>empty().collect(summarizingDouble(Double::doubleValue)));
        show(Stream.of(Integer.MAX_VALUE, 2).collect(summarizingInt(Integer::intValue)));
        show(Stream.of(Long.MAX_VALUE, 1L).collect(summarizingLong(Long::longValue)));
        show(Stream.of(1e16, 1.0, 1.0, -1e16).collect(summarizingDouble(Double::doubleValue)));
        show(Stream.of(-0.0, 0.0).collect(summarizingDouble(Double::doubleValue)));
        show(Stream.of(Double.POSITIVE_INFINITY, 1.0).collect(summarizingDouble(Double::doubleValue)));
        show(Stream.of(Double.NaN, 1.0).collect(summarizingDouble(Double::doubleValue)));
        Map<String, IntSummaryStatistics> groups = Stream.of("ab", "a", "ccc")
            .collect(groupingBy(s -> s.substring(0, 1), summarizingInt(String::length)));
        groups.get("a").accept(6);
        show(groups.get("a"));
        show(groups.get("c"));
        Collector<String, ?, IntSummaryStatistics> missing = summarizingInt(null);
        show(Stream.<String>empty().collect(missing));
        try {
            Stream.of("a").collect(missing);
            throw new AssertionError("missing mapper");
        } catch (NullPointerException expected) {
            System.out.println("null mapper");
        }
    }
}

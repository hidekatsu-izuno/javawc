import java.util.Map;
import java.util.stream.Collector;
import java.util.stream.Stream;

import static java.util.stream.Collectors.*;

public class NumericCollectorsProbe {
    static <A, R> void test(Collector<Integer, A, R> collector) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, -7);
        collector.accumulator().accept(right, 3);
        collector.accumulator().accept(right, 11);
        A combined = collector.combiner().apply(left, right);
        System.out.println(collector.finisher().apply(combined) + "/" + collector.characteristics().size());
        System.out.println(Stream.<Integer>empty().collect(collector));
        System.out.println(Stream.of(-7, 3, 11).collect(collector));
    }

    static int calls;

    static double mapped(double value) {
        calls++;
        return value;
    }

    static <A> void floating(Collector<Double, A, Double> collector) {
        calls = 0;
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, -1e16);
        collector.accumulator().accept(right, 1e16);
        collector.accumulator().accept(right, 1.0);
        A combined = collector.combiner().apply(left, right);
        System.out.println(Double.doubleToLongBits(collector.finisher().apply(combined)) + "/" + calls);
        checkBits(collector);
        checkBits(collector, -0.0);
        checkBits(collector, 1e16, 1.0, 1.0, -1e16);
        checkBits(collector, 1e16, 1.0, -1e16, 1.0);
        checkBits(collector, Double.MAX_VALUE, Double.MAX_VALUE, 1.0);
        checkBits(collector, Double.NaN, 0.0);
        checkBits(collector, Double.POSITIVE_INFINITY, 1.0);
        checkBits(collector, Double.NEGATIVE_INFINITY, -1.0);
        checkBits(collector, Double.NEGATIVE_INFINITY, Double.POSITIVE_INFINITY);
        checkBits(collector, Double.MIN_VALUE, Double.MIN_VALUE, Double.MIN_VALUE);
    }

    static void checkBits(Collector<Double, ?, Double> collector, Double... values) {
        calls = 0;
        double value = Stream.of(values).collect(collector);
        System.out.println(Double.doubleToLongBits(value) + "/" + calls);
    }

    public static void main(String[] args) {
        floating(summingDouble(NumericCollectorsProbe::mapped));
        floating(averagingDouble(NumericCollectorsProbe::mapped));
        Map<Integer, Double> grouped = Stream.of("a", "xx", "b").collect(
            groupingBy(String::length, summingDouble(s -> s.length() + 0.25)));
        System.out.println(grouped.get(1) + "/" + grouped.get(2));
        test(counting());
        test(summingInt(x -> x * 3));
        test(summingLong(x -> x * 5000000000L));
        test(averagingInt(Integer::intValue));
        test(averagingLong(x -> x * -3000000000L));
        System.out.println(Stream.of(Integer.MAX_VALUE, 1).collect(summingInt(Integer::intValue)));
        System.out.println(Stream.of(Long.MAX_VALUE, 1L).collect(summingLong(Long::longValue)));
        System.out.println(Stream.of(Integer.MAX_VALUE, 1).collect(averagingInt(Integer::intValue)));
        double overflow = Stream.of(Long.MAX_VALUE, 1L).collect(averagingLong(Long::longValue));
        System.out.println(Double.doubleToLongBits(overflow));
        System.out.println(Stream.of("a", null, "b").collect(counting()));
        Map<Integer, Long> counts = Stream.of("a", "aa", "b", "c").collect(groupingBy(String::length, counting()));
        System.out.println(counts.get(1) + "/" + counts.get(2));
        Map<String, Double> means = Stream.of("a", "abc", "zz").collect(
            groupingBy(s -> s.substring(0, 1), averagingInt(String::length)));
        System.out.println(means.get("a") + "/" + means.get("z"));
        Collector<String, ?, Integer> invalid = summingInt(null);
        System.out.println(Stream.<String>empty().collect(invalid));
        try {
            Stream.of("a").collect(invalid);
            throw new AssertionError("null mapper");
        } catch (NullPointerException expected) {
            System.out.println("null mapper");
        }
    }
}

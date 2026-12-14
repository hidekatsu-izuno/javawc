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

    public static void main(String[] args) {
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

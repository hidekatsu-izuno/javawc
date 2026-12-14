import java.util.Comparator;
import java.util.Map;
import java.util.Optional;
import java.util.function.BinaryOperator;
import java.util.stream.Collector;
import java.util.stream.Stream;

import static java.util.stream.Collectors.*;

public class ReducingCollectorsProbe {
    static <A, R> void check(Collector<String, A, R> collector) {
        System.out.println(Stream.<String>empty().collect(collector));
        System.out.println(Stream.of("b", "aaa", "c", "ddd").collect(collector));
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(right, "abc");
        left = collector.combiner().apply(left, right);
        left = collector.combiner().apply(left, collector.supplier().get());
        collector.accumulator().accept(left, "de");
        right = collector.supplier().get();
        collector.accumulator().accept(right, "f");
        collector.accumulator().accept(right, "ghi");
        A both = collector.combiner().apply(left, right);
        System.out.println(collector.finisher().apply(both) + "/" + collector.characteristics().size());
    }

    public static void main(String[] args) {
        Comparator<String> length = (a, b) -> a.length() - b.length();
        check(minBy(length));
        check(maxBy(length));
        check(reducing((a, b) -> a + ":" + b));
        check(reducing("", String::concat));
        check(reducing(0, String::length, Integer::sum));
        Map<Integer, Optional<String>> grouped = Stream.of("bb", "a", "dd", "c")
            .collect(groupingBy(String::length, maxBy(String::compareTo)));
        System.out.println(grouped.get(1).get() + "/" + grouped.get(2).get());
        System.out.println(Stream.of("a", "b").collect(reducing((a, b) -> null)));
        System.out.println(Stream.of(null, "b").collect(reducing((a, b) -> a == null ? "seen-null" : b)));
        System.out.println(Stream.of("x").collect(reducing((BinaryOperator<String>) null)));
        try {
            Stream.of("x", "y").collect(reducing((BinaryOperator<String>) null));
            throw new AssertionError("missing operator");
        } catch (NullPointerException expected) {
            System.out.println("null operator");
        }
        try {
            minBy(null);
            throw new AssertionError("missing comparator");
        } catch (NullPointerException expected) {
            System.out.println("null comparator");
        }
    }
}

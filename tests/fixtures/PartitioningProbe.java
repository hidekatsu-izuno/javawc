import java.util.List;
import java.util.Map;
import java.util.stream.Collector;
import java.util.stream.Stream;

import static java.util.stream.Collectors.*;
import static java.util.stream.Collector.Characteristics.*;

public class PartitioningProbe {
    static int index;
    static StringBuilder trace = new StringBuilder();

    static <A> void combine(Collector<String, A, Map<Boolean, String>> partition) {
        A left = partition.supplier().get();
        A right = partition.supplier().get();
        partition.accumulator().accept(left, "a");
        partition.accumulator().accept(left, "cc");
        partition.accumulator().accept(right, "bb");
        A both = partition.combiner().apply(left, right);
        System.out.println((both == left) + "/" + partition.finisher().apply(both));
        System.out.println(trace);
        System.out.println(partition.characteristics().size());
    }

    public static void main(String[] args) {
        Collector<Integer, ?, Map<Boolean, List<Integer>>> even = partitioningBy(x -> x % 2 == 0);
        System.out.println(even.characteristics().contains(IDENTITY_FINISH));
        System.out.println(Stream.<Integer>empty().collect(even));
        System.out.println(Stream.of(1, 3).collect(even));
        Map<Boolean, List<Integer>> result = Stream.of(2, 1, 4, 6, 3).collect(even);
        result.get(false).add(5);
        System.out.println(result);
        try {
            result.put(true, result.get(false));
            throw new AssertionError("mutable partition");
        } catch (UnsupportedOperationException expected) {
            System.out.println("fixed keys");
        }
        System.out.println(Stream.of("a", "bb", "cc").collect(partitioningBy(s -> s.length() == 1, counting())));
        System.out.println(Stream.<String>empty().collect(partitioningBy(String::isEmpty, joining(","))));
        System.out.println(Stream.of("a", "b").collect(partitioningBy(String::isEmpty, summingInt(String::length))));
        System.out.println(Stream.of(1, 2, 3).collect(partitioningBy(i -> i > 1, partitioningBy(i -> i == 3))));
        Collector<String, StringBuilder, String> traced = Collector.of(
            () -> new StringBuilder().append(++index),
            (acc, value) -> acc.append(value),
            (a, b) -> {
                trace.append("c").append(a);
                return new StringBuilder().append(a).append("+").append(b);
            },
            acc -> { trace.append("f").append(acc); return acc.toString(); },
            UNORDERED);
        combine(partitioningBy(s -> s.length() == 2, traced));
        Collector<String, ?, Map<Boolean, List<String>>> missing = partitioningBy(null);
        System.out.println(Stream.<String>empty().collect(missing));
        try {
            Stream.of("x").collect(missing);
            throw new AssertionError("accepted null predicate");
        } catch (NullPointerException expected) {
            System.out.println("null predicate");
        }
    }
}

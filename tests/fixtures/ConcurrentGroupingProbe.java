import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.stream.Collector;
import java.util.stream.Stream;
import static java.util.stream.Collectors.*;
import static java.util.stream.Collector.Characteristics.*;

public class ConcurrentGroupingProbe {
    static final class Custom<K,V> extends ConcurrentHashMap<K,V> {}
    static Object bucket;
    static void flags(Collector<?, ?, ?> collector) {
        System.out.println(collector.characteristics().contains(CONCURRENT) + "/"
            + collector.characteristics().contains(UNORDERED) + "/"
            + collector.characteristics().contains(IDENTITY_FINISH));
    }
    static <A> void combine(Collector<String, A, ConcurrentMap<Integer, String>> collector) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, "a");
        collector.accumulator().accept(right, "b");
        collector.accumulator().accept(right, "cc");
        ConcurrentMap<Integer, String> result = collector.finisher().apply(collector.combiner().apply(left, right));
        System.out.println((result == left) + "/" + result.get(1) + "/" + result.get(2));
    }
    static void add(StringBuilder target, String value) {
        bucket = target;
        System.out.println(value + "/" + Thread.holdsLock(target));
        if (value.equals("throw")) throw new IllegalStateException("accumulator");
        target.append(value);
    }

    public static void main(String[] args) {
        Collector<String, ?, ConcurrentMap<Integer, List<String>>> basic = groupingByConcurrent(String::length);
        flags(basic);
        ConcurrentMap<Integer, List<String>> lists = Stream.of("a", "bb", "c").collect(basic);
        System.out.println(lists.getClass().getName() + "/" + lists.get(1) + "/" + lists.get(2));
        Collector<String, ?, ConcurrentMap<Integer, String>> joined = groupingByConcurrent(String::length, joining(","));
        flags(joined);
        combine(joined);
        Custom<Integer, Long> counts = Stream.of("a", "bb", "c").collect(
            groupingByConcurrent(String::length, Custom::new, counting()));
        System.out.println(counts.getClass().getName() + "/" + counts.get(1) + "/" + counts.get(2));
        Collector<String, StringBuilder, StringBuilder> plain =
            Collector.of(StringBuilder::new, ConcurrentGroupingProbe::add, StringBuilder::append);
        Collector<String, StringBuilder, StringBuilder> concurrent =
            Collector.of(StringBuilder::new, ConcurrentGroupingProbe::add, StringBuilder::append, CONCURRENT);
        Stream.of("one", "two").collect(groupingByConcurrent(s -> 1, plain));
        System.out.println(Thread.holdsLock(bucket));
        Stream.of("three").collect(groupingByConcurrent(s -> 1, concurrent));
        try {
            Stream.of("throw").collect(groupingByConcurrent(s -> 1, plain));
            throw new AssertionError("missing accumulator exception");
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage() + "/" + Thread.holdsLock(bucket));
        }
        try {
            Stream.of("x").collect(groupingByConcurrent(s -> null));
            throw new AssertionError("accepted null key");
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }
}

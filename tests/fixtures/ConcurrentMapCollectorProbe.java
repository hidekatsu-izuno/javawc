import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.function.BiFunction;
import java.util.stream.Collector;
import java.util.stream.Stream;
import static java.util.stream.Collectors.toConcurrentMap;
import static java.util.stream.Collector.Characteristics.*;

public class ConcurrentMapCollectorProbe {
    static final class Custom extends ConcurrentHashMap<Integer, String> {
        public String merge(Integer key, String value, BiFunction<? super String, ? super String, ? extends String> merger) {
            System.out.println("merge " + key + "/" + value);
            return super.merge(key, value, merger);
        }
    }

    static <A, M extends ConcurrentMap<Integer, String>> void combine(Collector<String, A, M> collector) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, "a");
        collector.accumulator().accept(right, "b");
        try {
            A combined = collector.combiner().apply(left, right);
            M map = collector.finisher().apply(combined);
            System.out.println((map == left) + "/" + map.get(1));
        } catch (IllegalStateException duplicate) {
            System.out.println(duplicate.getMessage());
        }
    }

    static void rejectNull(Runnable r) {
        try {
            r.run();
            throw new AssertionError("accepted null");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        Collector<String, ?, ConcurrentMap<Integer, String>> unique = toConcurrentMap(String::length, s -> s);
        System.out.println(unique.characteristics().contains(CONCURRENT) + "/"
            + unique.characteristics().contains(UNORDERED) + "/" + unique.characteristics().contains(IDENTITY_FINISH));
        try {
            unique.characteristics().remove(CONCURRENT);
            throw new AssertionError("mutable flags");
        } catch (UnsupportedOperationException expected) {
            System.out.println("fixed");
        }
        ConcurrentMap<Integer, String> map = Stream.of("aa", "b").collect(unique);
        System.out.println(map.getClass().getName() + "/" + map.get(1) + "/" + map.get(2));
        try {
            Stream.of("a", "b").collect(unique);
            throw new AssertionError("accepted duplicate");
        } catch (IllegalStateException duplicate) {
            System.out.println(duplicate.getMessage());
        }
        combine(unique);
        combine(toConcurrentMap(String::length, s -> s, String::concat));
        combine(toConcurrentMap(String::length, s -> s, String::concat, Custom::new));
        Custom custom = Stream.of("a", "b", "cc").collect(toConcurrentMap(String::length, s -> s, String::concat, Custom::new));
        System.out.println(custom.get(1) + "/" + custom.get(2));
        System.out.println(Stream.of("a", "b").collect(toConcurrentMap(String::length, s -> s, (a, b) -> null)).size());
        rejectNull(() -> Stream.of("a").collect(toConcurrentMap(s -> null, s -> s)));
        rejectNull(() -> Stream.of("a").collect(toConcurrentMap(s -> s, s -> null)));
        rejectNull(() -> Stream.of("a").collect(toConcurrentMap(null, s -> s)));
    }
}

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.stream.Collector;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class CollectorsToMapProbe {
    private static final class MergeMap extends LinkedHashMap<String, String> {
        @Override
        public String merge(String key, String value,
                            BiFunction<? super String, ? super String, ? extends String> merge) {
            System.out.println("merge " + key + " " + value);
            return super.merge(key, value, merge);
        }
    }

    private static <T, A, R> void combine(Collector<T, A, R> collector, T first, T second) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, first);
        collector.accumulator().accept(right, second);
        try {
            A result = collector.combiner().apply(left, right);
            System.out.println((result == left) + " | " + collector.finisher().apply(result));
        } catch (IllegalStateException duplicate) {
            System.out.println(duplicate.getMessage());
        }
    }

    public static void main(String[] args) {
        Collector<String, ?, Map<String, String>> unique = Collectors.toMap(
                s -> s.substring(0, 1), s -> s.substring(1));
        System.out.println(unique.characteristics());
        try {
            unique.characteristics().clear();
        } catch (UnsupportedOperationException immutable) {
            System.out.println("immutable");
        }
        Map<String, String> simple = Stream.of("ax", "by").collect(unique);
        System.out.println(simple.getClass().getName() + " | " + simple.get("a") + " | "
                + simple.get("b") + " | " + simple.size());

        try {
            Stream.of("ax", "ay").collect(unique);
        } catch (IllegalStateException duplicate) {
            System.out.println(duplicate.getMessage());
        }
        combine(unique, "ax", "ay");
        combine(unique, "ax", "by");

        Map<String, String> nullKey = Stream.of("value").collect(
                Collectors.toMap(s -> (String) null, Function.identity()));
        System.out.println(nullKey.get(null) + " | " + nullKey.containsKey(null));
        try {
            Stream.of("value").collect(Collectors.toMap(Function.identity(), s -> null));
        } catch (NullPointerException error) {
            System.out.println(error.getClass().getName());
        }
        Map<String, String> removed = Stream.of("ax", "ay", "az").collect(
                Collectors.toMap(s -> "key", s -> s.substring(1), (a, b) -> null));
        System.out.println(removed.get("key"));

        Collector<String, ?, MergeMap> custom = Collectors.toMap(
                s -> s.substring(0, 1), s -> s.substring(1), (a, b) -> a + "+" + b,
                MergeMap::new);
        System.out.println(Stream.of("bx", "ay", "bz").collect(custom));
        combine(custom, "bx", "bz");
        System.out.println(Stream.<String>empty().collect(
                Collectors.toMap(null, Function.identity())).size());
    }
}

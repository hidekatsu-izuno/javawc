import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.stream.Collector;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class GroupingCollectorProbe {
    static class ObservedMap<K, V> extends LinkedHashMap<K, V> {
        int computations;
        int finishes;
        int merges;

        public V computeIfAbsent(K key, Function<? super K, ? extends V> function) {
            computations++;
            return super.computeIfAbsent(key, function);
        }

        public V merge(K key, V value, BiFunction<? super V, ? super V, ? extends V> function) {
            merges++;
            return super.merge(key, value, function);
        }

        public void replaceAll(BiFunction<? super K, ? super V, ? extends V> function) {
            finishes++;
            super.replaceAll(function);
        }
    }

    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    public static void main(String[] args) {
        Map<Integer, List<String>> basic = Stream.of("one", "to", "six", "on")
            .collect(Collectors.groupingBy(String::length));
        check(basic.get(3).toString().equals("[one, six]"));
        check(basic.get(2).toString().equals("[to, on]"));
        check(Stream.<String>empty().collect(Collectors.groupingBy(String::length)).isEmpty());

        ObservedMap<Integer, String> joined = Stream.of("one", "to", "six", "on")
            .collect(Collectors.groupingBy(String::length, ObservedMap::new,
                Collectors.joining(":", "[", "]")));
        check(joined.computations == 4 && joined.finishes == 1);
        System.out.println(joined);
        System.out.println(joined.entrySet().stream()
            .sorted(Comparator.comparing(entry -> entry.getKey().toString()))
            .map(Map.Entry::getValue)
            .collect(Collectors.joining(",")));

        Collector<String, List<String>, List<String>> downstream = Collector.of(
            ArrayList::new, List::add, (left, right) -> {
                if (left.get(0).equals("rm")) return null;
                left.addAll(right);
                return left;
            });
        checkCombiner(Collectors.groupingBy(String::length, ObservedMap::new, downstream));

        Collector<String, ?, Map<Integer, List<String>>> grouped =
            Collectors.groupingBy(String::length, Collectors.toList());
        check(grouped.characteristics().contains(Collector.Characteristics.IDENTITY_FINISH));
        check(grouped.characteristics().size() == 1);
        try {
            grouped.characteristics().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {}
        check(Collectors.groupingBy(String::length, Collectors.joining()).characteristics().isEmpty());
        try {
            Stream.of("null").collect(Collectors.groupingBy(value -> null));
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }

        Map<Integer, Map<Character, List<String>>> nested = Stream.of("one", "two", "ten")
            .collect(Collectors.groupingBy(String::length,
                Collectors.groupingBy(value -> value.charAt(0))));
        check(nested.get(3).get('t').toString().equals("[two, ten]"));
        Map<Integer, String> mapped = Stream.of("zero", "one", "nine")
            .collect(Collectors.groupingBy(String::length,
                Collectors.mapping(value -> value.substring(0, 1), Collectors.joining(","))));
        check(mapped.get(4).equals("z,n") && mapped.get(3).equals("o"));
        System.out.println("grouping");
    }

    static <A> void checkCombiner(Collector<String, A, ObservedMap<Integer, List<String>>> group) {
        A left = group.supplier().get();
        A right = group.supplier().get();
        group.accumulator().accept(left, "rm");
        group.accumulator().accept(left, "one");
        group.accumulator().accept(right, "no");
        group.accumulator().accept(right, "six");
        group.accumulator().accept(right, "four");
        check(group.combiner().apply(left, right) == left);
        ObservedMap<Integer, List<String>> merged = group.finisher().apply(left);
        check(merged == left && merged.merges == 3);
        check(!merged.containsKey(2));
        System.out.println(merged);
    }
}

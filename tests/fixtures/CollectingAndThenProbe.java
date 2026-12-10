import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.EnumSet;
import java.util.LinkedHashSet;
import java.util.Set;
import java.util.function.BiConsumer;
import java.util.function.BinaryOperator;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.stream.Collector;
import java.util.stream.Collector.Characteristics;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class CollectingAndThenProbe {
    private static final StringBuilder trace = new StringBuilder();

    private static final class Downstream implements Collector<String, ArrayList<String>, ArrayList<String>> {
        private final Set<Characteristics> flags;
        private final Supplier<ArrayList<String>> supplier = ArrayList::new;
        private final BiConsumer<ArrayList<String>, String> accumulator = ArrayList::add;
        private final BinaryOperator<ArrayList<String>> combiner = (left, right) -> {
            left.addAll(right);
            return left;
        };
        private final Function<ArrayList<String>, ArrayList<String>> finisher = new Finisher();

        Downstream(Set<Characteristics> flags) {
            this.flags = flags;
        }

        @Override
        public Set<Characteristics> characteristics() {
            trace.append('c');
            return flags;
        }

        @Override
        public Supplier<ArrayList<String>> supplier() {
            trace.append('s');
            return supplier;
        }

        @Override
        public BiConsumer<ArrayList<String>, String> accumulator() {
            trace.append('a');
            return accumulator;
        }

        @Override
        public BinaryOperator<ArrayList<String>> combiner() {
            trace.append('b');
            return combiner;
        }

        @Override
        public Function<ArrayList<String>, ArrayList<String>> finisher() {
            trace.append('f');
            return finisher;
        }
    }

    private static final class Finisher implements Function<ArrayList<String>, ArrayList<String>> {
        @Override
        public ArrayList<String> apply(ArrayList<String> values) {
            trace.append('d');
            return values;
        }

        @Override
        public <V> Function<ArrayList<String>, V> andThen(
                Function<? super ArrayList<String>, ? extends V> next) {
            trace.append('o');
            return Function.super.andThen(next);
        }
    }

    public static void main(String[] args) {
        EnumSet<Characteristics> all = EnumSet.allOf(Characteristics.class);
        Downstream downstream = new Downstream(all);
        Collector<String, ArrayList<String>, String> wrapped = Collectors.collectingAndThen(downstream, values -> {
            trace.append('n');
            return values.toString();
        });
        System.out.println(trace);
        System.out.println(wrapped.supplier() == downstream.supplier
                && wrapped.accumulator() == downstream.accumulator && wrapped.combiner() == downstream.combiner);
        System.out.println(wrapped.characteristics());
        all.clear();
        System.out.println(wrapped.characteristics());
        try {
            wrapped.characteristics().add(Characteristics.IDENTITY_FINISH);
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        System.out.println(Stream.of("a", "b").collect(wrapped));
        System.out.println(trace);

        EnumSet<Characteristics> noId = EnumSet.of(Characteristics.UNORDERED);
        Collector<String, ?, ArrayList<String>> kept = Collectors.collectingAndThen(new Downstream(noId), x -> x);
        System.out.println(kept.characteristics() == noId);
        noId.add(Characteristics.CONCURRENT);
        System.out.println(kept.characteristics().contains(Characteristics.CONCURRENT));
        Collector<String, ?, ArrayList<String>> empty = Collectors.collectingAndThen(
                new Downstream(EnumSet.of(Characteristics.IDENTITY_FINISH)), x -> x);
        System.out.println(empty.characteristics() == Collections.<Characteristics>emptySet());

        Set<String> collection = Arrays.asList("b", "a", "b").stream().collect(
                Collectors.collectingAndThen(Collectors.toCollection(LinkedHashSet::new), Collections::unmodifiableSet));
        System.out.println(collection);
        try {
            collection.add("x");
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable result");
        }

        Function<String, String> first = value -> value + "1";
        Function<String, String> second = value -> value + "2";
        System.out.println(first.andThen(second).apply("x") + ":" + first.compose(second).apply("x"));
        System.out.println(first.andThen(value -> null).apply("x") == null);
        try {
            Collectors.collectingAndThen(downstream, null);
        } catch (NullPointerException expected) {
            System.out.println("null finisher");
        }
    }
}

import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collector;
import java.util.stream.Stream;
import static java.util.stream.Collectors.*;

public class FlatMappingProbe {
    static StringBuilder trace = new StringBuilder();

    static Stream<String> expand(String s) {
        trace.append("map-" + s + ";");
        if ("none".equals(s)) return null;
        Stream<String> stream = s.isEmpty() ? Stream.empty() : Stream.of(s, s + s);
        return stream.parallel()
            .peek(v -> trace.append("read-" + v + ";"))
            .onClose(() -> trace.append("close-" + s + ";"));
    }

    static <A> void combine(Collector<String, A, String> collector) {
        A left = collector.supplier().get();
        A right = collector.supplier().get();
        collector.accumulator().accept(left, "x");
        collector.accumulator().accept(right, "y");
        System.out.println(collector.finisher().apply(collector.combiner().apply(left, right)));
    }

    public static void main(String[] args) {
        Collector<String, ?, String> collector = flatMapping(FlatMappingProbe::expand, joining(":"));
        System.out.println(Stream.of("a", "none", "", "b").collect(collector));
        System.out.println(trace);
        combine(collector);
        Map<Integer, List<String>> grouped = Stream.of("a", "none", "b")
            .collect(groupingBy(String::length, flatMapping(FlatMappingProbe::expand, toList())));
        System.out.println(grouped.get(1) + "/" + grouped.get(4));
        Collector<String, ?, Set<String>> set = flatMapping(FlatMappingProbe::expand, toSet());
        System.out.println(set.characteristics().contains(Collector.Characteristics.UNORDERED)
            + "/" + set.characteristics().contains(Collector.Characteristics.IDENTITY_FINISH));
        System.out.println(Stream.of("x", "x").collect(set).size());
        System.out.println(Stream.of("a", "b").collect(flatMapping(FlatMappingProbe::expand,
            filtering(s -> s.length() > 1, mapping(String::length, toList())))));
        try {
            Stream.of("a").collect(flatMapping(s -> Stream.of(s)
                .onClose(() -> { throw new IllegalStateException("close"); }),
                mapping(v -> { throw new IllegalArgumentException("accumulate"); }, toList())));
            throw new AssertionError("downstream exception");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage() + "/" + e.getSuppressed()[0].getMessage());
        }
        try {
            Stream.of("a").collect(flatMapping(s -> Stream.of(s)
                .onClose(() -> { throw new IllegalStateException("close only"); }), toList()));
            throw new AssertionError("close exception");
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        IllegalStateException shared = new IllegalStateException("shared");
        try {
            Stream.of("a").collect(flatMapping(s -> Stream.of(s)
                .onClose(() -> { throw shared; }),
                mapping(v -> { throw shared; }, toList())));
            throw new AssertionError("same failure");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getSimpleName() + "/" + e.getMessage()
                + "/" + (e == shared) + "/" + (e.getCause() == shared)
                + "/" + e.getSuppressed().length + "/" + shared.getSuppressed().length);
        }
        try {
            Stream.empty().onClose(() -> { throw shared; }).onClose(() -> { throw shared; }).close();
            throw new AssertionError("same close handlers");
        } catch (RuntimeException e) {
            System.out.println("handlers/" + (e == shared) + "/" + e.getSuppressed().length);
        }
        Collector<String, ?, List<String>> missing = flatMapping(null, toList());
        System.out.println(Stream.<String>empty().collect(missing));
        try {
            Stream.of("a").collect(missing);
            throw new AssertionError("null mapper");
        } catch (NullPointerException e) {
            System.out.println("null mapper");
        }
        try {
            flatMapping(FlatMappingProbe::expand, null);
            throw new AssertionError("null collector");
        } catch (NullPointerException e) {
            System.out.println("null collector");
        }
    }
}

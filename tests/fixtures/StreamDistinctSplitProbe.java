import java.util.Spliterator;
import java.util.stream.*;

public class StreamDistinctSplitProbe {
    static int reads;
    static synchronized void read() { reads++; }

    static void describe(Spliterator<?> s) {
        System.out.println(s.estimateSize() + "/" + s.getExactSizeIfKnown() + "/" + s.characteristics());
    }

    static void drain(Spliterator<?> s) {
        describe(s);
        Spliterator<?> prefix = s.trySplit();
        if (prefix != null) {
            describe(prefix);
            Spliterator<?> first = prefix.trySplit();
            if (first != null) first.forEachRemaining(x -> System.out.print(x + " "));
            System.out.print("| ");
            prefix.forEachRemaining(x -> System.out.print(x + " "));
            System.out.println();
        }
        describe(s);
        s.forEachRemaining(x -> System.out.print(x + " "));
        System.out.println();
        describe(s);
    }

    static void batches() {
        Spliterator.OfInt values = IntStream.range(0, 6202).parallel()
            .map(n -> n % 3101).distinct().spliterator();
        describe(values);
        long[] result = {0, 0};
        for (Spliterator.OfInt part; (part = values.trySplit()) != null; ) {
            describe(part);
            part.forEachRemaining((int n) -> {
                result[0]++;
                result[1] = 31 * result[1] + n;
            });
            describe(values);
        }
        System.out.println(result[0] + "/" + result[1]);
    }

    static void suffixFirst() {
        reads = 0;
        Spliterator<String> suffix = Stream.of("a", null, "c", "a", null, "b", "a", null)
            .parallel().unordered().peek(x -> read()).distinct().spliterator();
        Spliterator<String> prefix = suffix.trySplit();
        System.out.println("split " + reads);
        suffix.forEachRemaining(x -> System.out.println("right " + x));
        prefix.forEachRemaining(x -> System.out.println("left " + x));
        System.out.println("end " + reads);
    }

    public static void main(String[] args) {
        Spliterator<String> ref = Stream.of("c", "a", null, "c", "b", null, "a", "d")
            .parallel().peek(x -> read()).distinct().spliterator();
        System.out.println("created " + reads);
        describe(ref);
        System.out.println("bound " + reads);
        drain(ref);
        drain(IntStream.of(3, 1, 3, 2, 5, 2, 3).parallel().distinct().spliterator());
        drain(LongStream.of(3, 9000000000L, 3, 2, 5, 2, 3).parallel().distinct().spliterator());
        drain(DoubleStream.of(Double.NaN, 0.0, -0.0, 0.0, Double.NaN, 1.5).parallel()
            .distinct().spliterator());
        drain(IntStream.range(1, 9).parallel().distinct().spliterator());
        drain(Stream.of("a", "b", "a", "d", "c").parallel().distinct().skip(1).limit(2).spliterator());
        drain(Stream.of("x", "y", "z", "y", "z", "q").parallel().unordered().distinct().spliterator());
        drain(IntStream.of(1, 1, 1).parallel().distinct().spliterator());
        drain(Stream.of("a", "b", "a").distinct().spliterator());
        drain(Stream.of("c", "a", "c", "b").parallel().sorted().distinct().spliterator());
        drain(IntStream.of(1, 3, 1, 3, 5, 9).parallel().distinct().sorted().spliterator());
        batches();
        suffixFirst();
    }
}

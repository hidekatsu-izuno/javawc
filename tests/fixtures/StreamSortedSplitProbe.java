import java.util.Spliterator;
import java.util.stream.*;

public class StreamSortedSplitProbe {
    static int reads;
    static synchronized void recordRead() {
        reads++;
    }

    static void describe(Spliterator<?> s) {
        System.out.println(s.estimateSize() + "/" + s.getExactSizeIfKnown() + "/" + s.characteristics());
    }
    static void drain(Spliterator<?> s) {
        describe(s);
        Spliterator<?> prefix = s.trySplit();
        if (prefix != null) {
            describe(prefix);
            prefix.forEachRemaining(n -> System.out.println(n));
        }
        describe(s);
        s.forEachRemaining(n -> System.out.println(n));
        describe(s);
    }
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        Spliterator.OfInt ints = IntStream.of(6, 2, -1, 4, -5, 0).parallel()
            .peek(n -> recordRead()).filter(n -> n >= 0).sorted()
            .peek(n -> trace.append('d').append(n)).spliterator();
        System.out.println("created " + reads + trace);
        describe(ints);
        System.out.println("size " + reads + trace);
        drain(ints);
        System.out.println("end " + reads + trace);

        Spliterator<String> words = Stream.of("ddd", "aa", "c", "bb", "e").parallel()
            .sorted((a,b) -> a.length() - b.length()).spliterator();
        drain(words);
        drain(Stream.of("z", "x", "y", "a").parallel().sorted().skip(1).spliterator());
        drain(LongStream.of(50, 20, 40, 10, 30).parallel().sorted().limit(4).spliterator());
        drain(DoubleStream.of(0.0, Double.NaN, -0.0, -0.5, 3.0).parallel().sorted().spliterator());
        drain(IntStream.range(0, 8).parallel().sorted().spliterator());
        drain(IntStream.of(9, 2, 8, 1).sorted().spliterator());

        Spliterator.OfInt splitFirst = IntStream.of(4, 1, 9, 3, 8, 2, 6).parallel()
            .sorted().map(n -> -n).sorted().spliterator();
        Spliterator.OfInt prefix = splitFirst.trySplit();
        prefix.tryAdvance((int n) -> System.out.println(n));
        Spliterator.OfInt rest = prefix.trySplit();
        System.out.println(rest == null);
        if (rest != null) rest.forEachRemaining((int n) -> System.out.println(n));
        prefix.forEachRemaining((int n) -> System.out.println(n));
        splitFirst.forEachRemaining((int n) -> System.out.println(n));

        // A real array prefix still splits after the first element.
        Spliterator.OfInt raw = IntStream.of(1, 2, 3, 4, 5, 6, 7, 8).spliterator().trySplit();
        raw.tryAdvance((int n) -> System.out.println(n));
        drain(raw);

        Spliterator<String> advanceFirst = Stream.of("z", "a", "g", "b").parallel()
            .filter(s -> !s.isEmpty()).sorted().spliterator();
        advanceFirst.tryAdvance(System.out::println);
        describe(advanceFirst);
        advanceFirst.forEachRemaining(System.out::println);
        drain(IntStream.empty().parallel().sorted().spliterator());

        Spliterator<String> failing = Stream.of("b", "a").parallel().sorted((a, b) -> {
            throw new IllegalArgumentException();
        }).spliterator();
        try {
            System.out.println(failing.characteristics());
        } catch (IllegalArgumentException e) {
            System.out.println("comparator failed");
        }
    }
}

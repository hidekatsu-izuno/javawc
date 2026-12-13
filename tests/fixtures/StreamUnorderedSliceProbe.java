import java.util.Spliterator;
import java.util.stream.*;

public class StreamUnorderedSliceProbe {
    static int reads;

    static void describe(Spliterator<?> split) {
        System.out.println(split.estimateSize() + "/" + split.getExactSizeIfKnown()
            + "/" + split.characteristics());
    }

    static void reverse(Spliterator<?> suffix) {
        describe(suffix);
        Spliterator<?> prefix = suffix.trySplit();
        if (prefix == null) throw new AssertionError();
        describe(prefix);
        describe(suffix);
        System.out.println("split " + reads);
        while (suffix.tryAdvance(x -> System.out.println("right " + x))) {}
        while (prefix.tryAdvance(x -> System.out.println("left " + x))) {}
        System.out.println("end " + reads);
    }

    static void reuse() {
        IntStream ints = IntStream.generate(() -> 7);
        System.out.println(ints == ints.unordered());
        System.out.println(ints.limit(3).sum());
        LongStream longs = LongStream.of(5, 6).unordered();
        System.out.println(longs == longs.unordered());
        System.out.println(longs.sum());
        DoubleStream doubles = DoubleStream.empty();
        System.out.println(doubles == doubles.unordered());
        System.out.println(doubles.count());
    }

    static void bulk() {
        Spliterator.OfInt rest = IntStream.range(0, 1000).parallel().unordered()
            .filter(n -> n % 3 != 0).skip(101).limit(400).spliterator();
        Spliterator.OfInt head = rest.trySplit();
        boolean[] seen = new boolean[1000];
        int[] total = {0};
        java.util.function.IntConsumer accept = n -> {
            if (n % 3 == 0 || seen[n]) throw new AssertionError();
            seen[n] = true;
            total[0]++;
        };
        rest.forEachRemaining(accept);
        head.forEachRemaining(accept);
        System.out.println(total[0]);
    }

    public static void main(String[] args) {
        reuse();
        bulk();
        describe(LongStream.range(0, 10).unordered().spliterator());
        describe(Stream.of("a", "b").sorted().unordered().spliterator());
        describe(DoubleStream.of(-1, 3).sorted().unordered().spliterator());
        reverse(Stream.of("a", null, "b", "c", "d", "e", "f", "g").parallel()
            .unordered().peek(x -> reads++).filter(x -> !"d".equals(x)).skip(2).limit(4).spliterator());
        reverse(IntStream.range(0, 16).parallel().unordered().filter(i -> i % 2 == 0)
            .skip(3).limit(4).spliterator());
        reverse(LongStream.range(0, 16).parallel().unordered().filter(i -> i < 8)
            .map(i -> i + 5000000000L).limit(3).spliterator());
        reverse(DoubleStream.of(1.5, -0.0, 0.0, Double.NaN, -1, 3, 7, -2).parallel()
            .unordered().filter(d -> !(d < 0)).limit(6).skip(3).spliterator());
        reverse(IntStream.range(0, 12).parallel().unordered().filter(i -> true)
            .skip(Long.MAX_VALUE).spliterator());
        reverse(IntStream.range(0, 12).parallel().unordered().skip(2).limit(7).spliterator());
        Spliterator.OfInt empty = IntStream.range(0, 8).parallel().unordered()
            .peek(x -> reads++).filter(i -> true).limit(0).spliterator();
        System.out.println(empty.trySplit() == null);
        System.out.println(empty.tryAdvance((int n) -> { throw new AssertionError(); }));
        System.out.println("empty " + reads);

        Spliterator.OfInt last = IntStream.range(0, 32).parallel().unordered()
            .filter(i -> true).limit(3).spliterator();
        Spliterator.OfInt first = last.trySplit();
        Spliterator.OfInt second = last.trySplit();
        if (first == null || second == null) throw new AssertionError();
        last.tryAdvance((int n) -> System.out.println(n));
        first.tryAdvance((int n) -> System.out.println(n));
        last.tryAdvance((int n) -> System.out.println(n));
        System.out.println(second.trySplit() == null);
        second.forEachRemaining((int n) -> { throw new AssertionError(); });
        first.forEachRemaining((int n) -> { throw new AssertionError(); });
    }
}

import java.util.Arrays;
import java.util.Spliterator;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;

public class PrimitiveConcatProbe {
    private static int calls;

    public static void main(String[] args) {
        IntStream left = IntStream.range(1, 4);
        IntStream both = IntStream.concat(left, IntStream.range(6, 10).parallel());
        System.out.println(both.isParallel());
        try {
            left.sum();
        } catch (IllegalStateException expected) {
            System.out.println("claimed");
        }
        Spliterator.OfInt ints = both.spliterator();
        System.out.println(ints.getExactSizeIfKnown());
        System.out.println(ints.characteristics());
        try {
            ints.getComparator();
        } catch (IllegalStateException expected) {
            System.out.println("unsorted");
        }
        ints.tryAdvance((int n) -> System.out.println(n));
        Spliterator.OfInt first = ints.trySplit();
        System.out.println(first.estimateSize());
        System.out.println(ints.estimateSize());
        System.out.println(ints.getComparator() == null);
        first.forEachRemaining((int n) -> System.out.println(n));
        ints.forEachRemaining((int n) -> System.out.println(n));

        DoubleStream joined = DoubleStream.concat(DoubleStream.of(-0.0, Double.NaN).parallel(),
            DoubleStream.of(1.25, Double.POSITIVE_INFINITY));
        System.out.println(joined.isParallel());
        Spliterator.OfDouble doubles = joined.spliterator();
        System.out.println(doubles.getExactSizeIfKnown());
        doubles.trySplit().forEachRemaining((double n) -> System.out.println(n));
        doubles.forEachRemaining((double n) -> System.out.println(n));

        System.out.println(Arrays.toString(IntStream.concat(IntStream.empty(),
            IntStream.concat(IntStream.of(-1, 2), IntStream.of(3))).map(n -> 2 * n).toArray()));
        System.out.println(Arrays.toString(DoubleStream.concat(DoubleStream.of(1.5, 2.5),
            DoubleStream.generate(() -> { calls++; return -1; })).limit(3).toArray()));
        System.out.println(calls);
        IntStream infinite = IntStream.concat(IntStream.generate(() -> 42),
            IntStream.generate(() -> { calls++; return 7; }));
        System.out.println(infinite.findFirst().getAsInt());
        System.out.println(calls);

        StringBuilder inner = new StringBuilder();
        IntStream nested = IntStream.of(1, 2).flatMap(n ->
            IntStream.of(n, n + 10).onClose(() -> inner.append(n)));
        System.out.println(IntStream.concat(nested, IntStream.of(3)).findFirst().getAsInt());
        System.out.println(inner);
        DoubleStream mapped = DoubleStream.of(1.0, 2.0).flatMap(n ->
            DoubleStream.of(n, n + 1.0).onClose(() -> inner.append('d')));
        System.out.println(DoubleStream.concat(DoubleStream.empty(), mapped)
            .findFirst().getAsDouble());
        System.out.println(inner);

        StringBuilder log = new StringBuilder();
        IntStream close = IntStream.concat(IntStream.of(1).onClose(() -> log.append('a')),
            IntStream.of(2).onClose(() -> log.append('b'))).onClose(() -> log.append('c'));
        System.out.println(close.sum());
        close.close();
        close.close();
        System.out.println(log);
        DoubleStream failing = DoubleStream.concat(
            DoubleStream.empty().onClose(() -> { throw new IllegalStateException("left"); }),
            DoubleStream.empty().onClose(() -> { throw new IllegalStateException("right"); }));
        try {
            failing.close();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
            System.out.println(expected.getSuppressed()[0].getMessage());
        }
        IntStream valid = IntStream.of(9);
        try {
            IntStream.concat(valid, null);
        } catch (NullPointerException expected) {
            System.out.println(valid.sum());
        }
    }
}

import java.util.Spliterator;
import java.util.stream.*;

public class StreamPipelineSplitProbe {
    private static void describe(Spliterator<?> split) {
        System.out.println(split.estimateSize() + "/" + split.getExactSizeIfKnown()
            + "/" + split.characteristics());
    }

    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        Spliterator.OfInt right = IntStream.rangeClosed(-3, 4).parallel()
            .peek(n -> trace.append('p').append(n))
            .filter(n -> (n & 1) == 0).map(n -> n * 3).spliterator();
        Spliterator.OfInt left = right.trySplit();
        Spliterator.OfInt start = left.trySplit();
        describe(start);
        describe(left);
        describe(right);
        System.out.println("before " + trace);
        start.forEachRemaining((int n) -> trace.append('v').append(n));
        left.forEachRemaining((int n) -> trace.append('v').append(n));
        right.forEachRemaining((int n) -> trace.append('v').append(n));
        System.out.println("after " + trace);
        System.out.println(IntStream.range(1, 10).parallel().map(n -> n + 2)
            .sequential().spliterator().trySplit() == null);

        Spliterator.OfLong longs = Stream.of("a", "bb", "ccc", "dddd").parallel()
            .mapToInt(String::length).asLongStream().map(n -> 10000000000L + n)
            .spliterator();
        Spliterator.OfLong before = longs.trySplit();
        describe(before);
        describe(longs);
        before.forEachRemaining((long n) -> System.out.println(n));
        longs.forEachRemaining((long n) -> System.out.println(n));

        Spliterator.OfDouble doubles = LongStream.of(0, 2, -1, 3, 4).parallel()
            .mapToDouble(n -> n * 1.5).filter(n -> n > 0).spliterator();
        Spliterator.OfDouble prefix = doubles.trySplit();
        describe(prefix);
        describe(doubles);
        prefix.forEachRemaining((double n) -> System.out.println(n));
        doubles.forEachRemaining((double n) -> System.out.println(n));

        Spliterator<Integer> refs = DoubleStream.of(1.5, -3.5, 6.25, 4.75).parallel()
            .mapToInt(n -> (int) n).boxed().spliterator();
        Spliterator<Integer> head = refs.trySplit();
        describe(head);
        describe(refs);
        head.forEachRemaining(n -> System.out.println(n));
        refs.forEachRemaining(n -> System.out.println(n));
    }
}

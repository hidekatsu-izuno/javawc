import java.util.Spliterator;
import java.util.stream.*;

public class StreamGenerateSplitProbe {
    private static int calls;

    private static void describe(Spliterator<?> split) {
        System.out.println(split.estimateSize() + "/" + split.getExactSizeIfKnown()
            + "/" + split.characteristics() + "/" + calls);
    }

    public static void main(String[] args) {
        Spliterator.OfInt ints = IntStream.generate(() -> ++calls).spliterator();
        describe(ints);
        Spliterator.OfInt first = ints.trySplit();
        describe(first);
        describe(ints);
        first.tryAdvance((int value) -> System.out.println(value));
        ints.tryAdvance((int value) -> System.out.println(value));
        describe(first);
        Spliterator.OfInt next = first.trySplit();
        describe(next);
        describe(first);
        describe(ints);
        int depth = 0;
        while (next.trySplit() != null) {
            if (++depth > 64) throw new AssertionError();
        }
        System.out.println(depth);
        describe(next);
        next.tryAdvance((int value) -> System.out.println(value));

        Spliterator.OfLong longs = LongStream.generate(() -> 5000000000L + ++calls).spliterator();
        longs.tryAdvance((long value) -> System.out.println(value));
        Spliterator.OfLong left = longs.trySplit();
        describe(left);
        describe(longs);
        left.tryAdvance((long value) -> System.out.println(value));
        longs.tryAdvance((long value) -> System.out.println(value));

        Spliterator.OfDouble doubles = DoubleStream.generate(() -> -0.5 * ++calls).spliterator();
        Spliterator.OfDouble part = doubles.trySplit();
        describe(part);
        describe(doubles);
        doubles.tryAdvance((double value) -> System.out.println(value));
        part.tryAdvance((double value) -> System.out.println(value));

        Spliterator<String> refs = Stream.generate(() -> "item" + ++calls).spliterator();
        Spliterator<String> prefix = refs.trySplit();
        describe(refs);
        describe(prefix);
        prefix.tryAdvance(System.out::println);
        refs.tryAdvance(System.out::println);
    }
}

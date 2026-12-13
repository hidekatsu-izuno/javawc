import java.util.Arrays;
import java.util.Iterator;
import java.util.Spliterator;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class StreamIterateProbe {
    static int calls;
    static int seen;
    static long sum;

    static void describe(Spliterator<?> s) {
        System.out.println(s.characteristics());
        System.out.println(s.estimateSize());
        System.out.println(s.getExactSizeIfKnown());
    }

    public static void main(String[] args) {
        Iterator<String> it = Stream.<String>iterate(null, x -> {
            calls++;
            return x == null ? "step" : null;
        }).limit(3).iterator();
        System.out.println(calls);
        while (it.hasNext()) {
            System.out.println(it.hasNext());
            System.out.println(it.next());
            System.out.println(calls);
        }
        try {
            Stream.iterate("seed", null);
        } catch (NullPointerException expected) {
            System.out.println("null operator");
        }
        System.out.println(Arrays.toString(Stream.iterate(1, i -> i * 2)
            .filter(i -> i > 3).limit(4).toArray()));

        Spliterator<Integer> source = Stream.iterate(0, i -> i + 1).spliterator();
        describe(source);
        source.tryAdvance(i -> System.out.println(i));
        Spliterator<Integer> first = source.trySplit();
        describe(first);
        Spliterator<Integer> second = source.trySplit();
        describe(second);
        source.tryAdvance(i -> System.out.println(i));
        second.forEachRemaining(i -> { seen++; sum += i; });
        System.out.println(seen);
        first.forEachRemaining(i -> { seen++; sum += i; });
        System.out.println(seen);
        System.out.println(sum);

        Spliterator.OfInt ints = IntStream.iterate(3, n -> n + 2).spliterator();
        Spliterator.OfInt prefix = ints.trySplit();
        describe(prefix);
        prefix.tryAdvance((int i) -> System.out.println(i));
        ints.tryAdvance((int i) -> System.out.println(i));
        Spliterator.OfDouble doubles = DoubleStream.iterate(-0.0, n -> n + 0.25).spliterator();
        Spliterator.OfDouble part = doubles.trySplit();
        describe(part);
        part.tryAdvance((double d) -> System.out.println(d));
        doubles.tryAdvance((double d) -> System.out.println(d));
        Spliterator.OfLong longs = LongStream.iterate(1L, n -> n + 10000000000L)
            .parallel().map(n -> -n).spliterator();
        Spliterator.OfLong left = longs.trySplit();
        left.tryAdvance((long l) -> System.out.println(l));
        longs.tryAdvance((long l) -> System.out.println(l));
    }
}

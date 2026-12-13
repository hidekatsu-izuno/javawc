import java.util.Arrays;
import java.util.Spliterator;
import java.util.stream.IntStream;
import java.util.stream.Stream;

public class StreamGuardedIterateProbe {
    static int tests;
    static int increments;

    public static void main(String[] args) {
        Stream<Integer> source = Stream.iterate(2, n -> { tests++; return n < 10; },
            n -> { increments++; return n * 2; });
        System.out.println(tests);
        Spliterator<Integer> tail = source.spliterator();
        Spliterator<Integer> head = tail.trySplit();
        System.out.println(tests);
        System.out.println(increments);
        System.out.println(tail.trySplit() == null);
        System.out.println(tail.tryAdvance(n -> System.out.println(n)));
        head.forEachRemaining(n -> System.out.println(n));
        System.out.println(tests);
        System.out.println(increments);
        System.out.println(Arrays.toString(Stream.<String>iterate(null, x -> x == null,
            x -> "end").toArray()));
        System.out.println(Stream.iterate(0, n -> false, n -> { throw new AssertionError(); }).count());
        System.out.println(Stream.iterate(1, n -> true, n -> { throw new AssertionError(); })
            .findFirst().get());
        try {
            Stream.iterate(1, null, n -> n);
        } catch (NullPointerException expected) {
            System.out.println("null predicate");
        }
        Spliterator.OfInt finite = IntStream.iterate(0, n -> n < 1026, n -> n + 1).spliterator();
        finite.trySplit();
        finite.trySplit().forEachRemaining((int n) -> System.out.println(n));
        System.out.println(finite.trySplit() == null);
    }
}

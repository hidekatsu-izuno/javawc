import java.util.Arrays;
import java.util.Spliterator;
import java.util.stream.StreamSupport;

public class StreamSupportSplitProbe {
    static int bindings;
    static int calls;
    static final int FLAGS = Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED;

    static Spliterator.OfInt ints() {
        bindings++;
        return Arrays.spliterator(new int[] {1, 2, 3, 4, 5, 6, 7, 8});
    }

    public static void main(String[] args) {
        Spliterator.OfLong tail = StreamSupport.intStream(StreamSupportSplitProbe::ints, FLAGS, true)
            .mapToLong(i -> { calls++; return i * 10000000000L; }).spliterator();
        System.out.println(bindings);
        Spliterator.OfLong head = tail.trySplit();
        Spliterator.OfLong first = head.trySplit();
        System.out.println(bindings);
        System.out.println(calls);
        System.out.println(first.getExactSizeIfKnown());
        System.out.println(head.estimateSize());
        System.out.println(tail.getExactSizeIfKnown());
        tail.forEachRemaining((long n) -> System.out.println(n));
        first.forEachRemaining((long n) -> System.out.println(n));
        head.forEachRemaining((long n) -> System.out.println(n));
        System.out.println(calls);

        Spliterator.OfInt filtered = StreamSupport.longStream(
            Arrays.spliterator(new long[] {-3, 1, 2, 6, 9}), true)
            .filter(n -> n % 3 == 0).mapToInt(n -> (int)n).spliterator();
        Spliterator.OfInt prefix = filtered.trySplit();
        System.out.println(prefix.getExactSizeIfKnown());
        prefix.forEachRemaining((int n) -> System.out.println(n));
        filtered.forEachRemaining((int n) -> System.out.println(n));

        Spliterator<Double> boxed = StreamSupport.doubleStream(
            () -> Arrays.spliterator(new double[] {-0.0, 1.5, Double.NaN}), FLAGS, true)
            .boxed().spliterator();
        Spliterator<Double> one = boxed.trySplit();
        System.out.println(one.trySplit() == null);
        one.forEachRemaining(n -> System.out.println(n.doubleValue()));
        boxed.forEachRemaining(n -> System.out.println(n.doubleValue()));
        System.out.println(StreamSupport.intStream(ints(), false).map(i -> i).spliterator().trySplit() == null);
    }
}

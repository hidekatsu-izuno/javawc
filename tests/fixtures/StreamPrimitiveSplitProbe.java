import java.util.Spliterator;
import java.util.stream.*;

public class StreamPrimitiveSplitProbe {
    static void split(Spliterator.OfInt rest) {
        Spliterator.OfInt prefix = rest.trySplit();
        System.out.println(prefix.estimateSize() + "/" + rest.getExactSizeIfKnown());
        prefix.forEachRemaining((int n) -> System.out.println(n));
        rest.forEachRemaining((int n) -> System.out.println(n));
    }

    public static void main(String[] args) {
        split(IntStream.range(-3, 5).spliterator());
        split(IntStream.of(-2, 0, 1, 3, 4).spliterator());
        Spliterator.OfDouble rest = DoubleStream.of(1.5, -0.0, 3.25, 4).spliterator();
        Spliterator.OfDouble prefix = rest.trySplit();
        System.out.println(prefix.estimateSize() + "/" + rest.getExactSizeIfKnown());
        prefix.tryAdvance((double n) -> System.out.println(n));
        prefix.forEachRemaining((double n) -> System.out.println(n));
        rest.forEachRemaining((double n) -> System.out.println(n));
        Spliterator<Integer> boxed = IntStream.of(3, 4).spliterator();
        boxed.tryAdvance((Integer n) -> System.out.println(n));
        boxed.forEachRemaining((Integer n) -> System.out.println(n));
    }
}

import java.util.Spliterator;
import java.util.stream.*;

public class StreamUnorderedWhileProbe {
    static int calls;

    static void describe(Spliterator<?> split) {
        System.out.println(split.estimateSize() + "/" + split.getExactSizeIfKnown()
            + "/" + split.characteristics() + "/" + calls);
    }

    static void reverse(Spliterator<?> right) {
        describe(right);
        Spliterator<?> left = right.trySplit();
        describe(left);
        right.forEachRemaining(x -> System.out.print("R" + x + " "));
        left.forEachRemaining(x -> System.out.print("L" + x + " "));
        System.out.println();
        describe(right);
        describe(left);
    }

    static void takeBoundary() {
        calls = 0;
        Spliterator.OfInt right = IntStream.range(0, 512).parallel().unordered()
            .takeWhile(n -> { calls++; return n < 256; }).spliterator();
        Spliterator.OfInt first = right.trySplit();
        Spliterator.OfInt second = right.trySplit();
        int[] count = {0};
        first.tryAdvance((int n) -> count[0]++);
        System.out.println(right.tryAdvance((int n) -> count[0]++));
        System.out.println(second.trySplit() == null);
        first.forEachRemaining((int n) -> count[0]++);
        System.out.println(count[0] + "/" + calls);
        describe(first);
    }

    static void dropBoundary(boolean startDropping) {
        calls = 0;
        Spliterator.OfLong right = LongStream.range(0, 256).parallel().unordered()
            .dropWhile(n -> { calls++; return n < (startDropping ? 130 : 128); }).spliterator();
        Spliterator.OfLong left = right.trySplit();
        right.tryAdvance((long n) -> System.out.println("right " + n));
        left.tryAdvance((long n) -> System.out.println("left " + n));
        left.tryAdvance((long n) -> System.out.println("next " + n));
        describe(left);
    }

    static void resume() {
        Spliterator.OfInt rest = IntStream.range(0, 10).parallel().unordered()
            .dropWhile(n -> {
                if (n == 1) throw new IllegalArgumentException();
                return n < 4;
            }).spliterator();
        try {
            rest.tryAdvance((int n) -> System.out.println("unexpected " + n));
        } catch (IllegalArgumentException e) {
            System.out.println("caught");
        }
        rest.tryAdvance((int n) -> System.out.println("resumed " + n));
    }

    static void generated() {
        calls = 0;
        Spliterator.OfInt suffix = IntStream.generate(() -> ++calls).parallel()
            .takeWhile(n -> n < 4).spliterator();
        Spliterator.OfInt prefix = suffix.trySplit();
        suffix.forEachRemaining((int n) -> System.out.println("suffix " + n));
        System.out.println(prefix.tryAdvance((int n) -> System.out.println("prefix " + n)));
        System.out.println("generated " + calls);
    }

    public static void main(String[] args) {
        reverse(Stream.of("a", null, "b", "c", "d", null, "e", "f").parallel()
            .unordered().takeWhile(s -> { calls++; return s != null; }).spliterator());
        reverse(Stream.of("a", null, "b", "c", "d", null, "e", "f").parallel()
            .unordered().dropWhile(s -> s != null).spliterator());
        reverse(IntStream.range(0, 12).parallel().unordered().dropWhile(n -> n % 4 != 1).spliterator());
        reverse(LongStream.of(5000000000L, 3, 2, 1).parallel().unordered().takeWhile(n -> n > 0).spliterator());
        reverse(DoubleStream.of(1.5, -0.0, 0.0, Double.NaN).parallel().unordered()
            .takeWhile(n -> !Double.isNaN(n)).spliterator());
        reverse(DoubleStream.of(1.5, -0.0, 0.0, Double.NaN).parallel().unordered()
            .dropWhile(n -> n > 0).spliterator());
        takeBoundary();
        dropBoundary(false);
        dropBoundary(true);
        resume();
        generated();
    }
}

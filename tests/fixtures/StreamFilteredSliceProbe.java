import java.util.Spliterator;
import java.util.stream.*;

public class StreamFilteredSliceProbe {
    static void drain(Spliterator<?> s) {
        long expected = s.getExactSizeIfKnown();
        int[] count = {0};
        s.forEachRemaining(x -> {
            count[0]++;
            System.out.print(x + " ");
        });
        if (expected >= 0 && count[0] != expected) throw new AssertionError();
    }

    static void check(Spliterator<?> s) {
        // OpenJDK can produce different partition trees depending on which
        // parallel tasks finish first. Check the exact sizes and encounter order.
        long total = s.getExactSizeIfKnown();
        System.out.print(total + "/" + s.estimateSize() + "/"
            + (s.characteristics() & ~Spliterator.SUBSIZED) + " ");
        Spliterator<?> left = s.trySplit();
        if (left == null && total > 1) throw new AssertionError();
        if (left != null) {
            long prefix = left.getExactSizeIfKnown();
            long rest = s.getExactSizeIfKnown();
            if (prefix < 0 || rest < 0 || prefix + rest != total) throw new AssertionError();
            drain(left);
        }
        drain(s);
        System.out.println();
    }

    public static void main(String[] args) {
        check(IntStream.range(0, 16).parallel().filter(n -> n % 2 == 0).skip(2).spliterator());
        check(LongStream.range(0, 16).parallel().filter(n -> n % 2 == 0).limit(5).spliterator());
        check(DoubleStream.of(1.5, -2, 3, 4, -1, 6, 7).parallel().filter(n -> n > 0)
            .skip(1).limit(3).spliterator());
        check(Stream.of("xx", "a", "b", "xx", "c", "d", "e", "f").parallel()
            .filter(s -> s.length() == 1).limit(5).skip(1).spliterator());
        check(IntStream.range(0, 10).parallel().filter(n -> n > 0).limit(100).spliterator());
        check(IntStream.range(0, 10).parallel().filter(n -> n > 0).skip(100).spliterator());
        check(IntStream.range(0, 10).parallel().filter(n -> n > 0).limit(0).spliterator());
        check(IntStream.range(0, 10).parallel().filter(n -> n > 0).skip(3).limit(3).spliterator());
        check(Stream.of("a", null, "c", "d", null, "x").parallel()
            .filter(s -> s == null || !"d".equals(s)).skip(1).limit(3).spliterator());
        check(LongStream.of(5000000000L, -1L, 9000000000L, -2L, 4000000000L).parallel()
            .filter(n -> n > 0).limit(2).spliterator());
        check(DoubleStream.of(Double.NaN, 1.5, -0.0, 0.0, -2.5).parallel()
            .filter(n -> n != 1.5).limit(4).spliterator());
        check(IntStream.range(0, 10).filter(n -> n > 0).skip(3).limit(3).spliterator());
    }
}

import java.util.Spliterator;
import java.util.stream.*;

public class StreamSliceSplitProbe {
    static void dump(Spliterator<?> values) {
        System.out.print("(" + values.estimateSize() + "/" + values.getExactSizeIfKnown()
            + "/" + values.characteristics() + " ");
        Spliterator<?> left = values.trySplit();
        if (left == null) {
            values.forEachRemaining(n -> System.out.print(n + " "));
        } else {
            dump(left);
            dump(values);
        }
        System.out.print(")");
    }

    static void check(Spliterator<?> values) {
        dump(values);
        System.out.println();
    }

    // Include each split boundary as well as its elements in the comparison.
    static long fingerprint(Spliterator.OfInt values) {
        long size = values.estimateSize();
        Spliterator.OfInt left = values.trySplit();
        if (left != null) return (fingerprint(left) * 31 + fingerprint(values)) * 11 + size;
        long[] result = {size};
        values.forEachRemaining((int n) -> result[0] = result[0] * 17 + n);
        return result[0];
    }

    static void checkBoundaries() {
        for (int size = 1; size <= 12; size++) {
            long result = 0;
            for (int skip = 0; skip <= size + 1; skip++) {
                for (int limit = 0; limit <= size + 1; limit++) {
                    result = 31 * result + fingerprint(IntStream.rangeClosed(1, size)
                        .parallel().skip(skip).limit(limit).spliterator());
                    result = 31 * result + fingerprint(IntStream.rangeClosed(1, size)
                        .parallel().limit(limit).skip(skip).spliterator());
                }
            }
            System.out.println(size + " " + result);
        }
    }

    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        check(IntStream.rangeClosed(1, 16).parallel()
              .peek(n -> trace.append(n).append(',')).skip(10).limit(4)
              .map(n -> n * 10).spliterator());
        System.out.println(trace);
        check(LongStream.range(0, 20).parallel().limit(7).skip(2).spliterator());
        check(DoubleStream.of(1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5).parallel()
              .skip(1).limit(4).spliterator());
        check(Stream.of("a","b","c","d","e","f","g","h").parallel()
              .skip(1).limit(6).skip(1).limit(3).spliterator());
        check(IntStream.range(0, 8).parallel().limit(0).spliterator());
        check(IntStream.range(0, 8).parallel().peek(n -> trace.append(n))
              .skip(Long.MAX_VALUE).spliterator());
        System.out.println(trace);
        check(LongStream.range(0, 5).parallel().limit(Long.MAX_VALUE).spliterator());
        check(IntStream.range(0, 6).skip(1).limit(3).spliterator());
        Spliterator.OfInt partial = IntStream.range(0, 16).parallel().skip(3).limit(9).spliterator();
        partial.tryAdvance((int n) -> System.out.println(n));
        check(partial);
        Spliterator<String> words = Stream.of("a", "b", "c", "d", "e", "f")
            .parallel().skip(1).limit(4).spliterator();
        words.tryAdvance(System.out::println);
        check(words);
        Spliterator.OfLong wide = LongStream.range(0, 1L << 40).parallel()
            .peek(n -> {
                if (n < (1L << 40) - 4) throw new AssertionError();
            }).skip((1L << 40) - 4).limit(3).spliterator();
        check(wide);
        checkBoundaries();
    }
}

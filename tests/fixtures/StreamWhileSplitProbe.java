import java.util.Spliterator;
import java.util.stream.*;

public class StreamWhileSplitProbe {
    static void check(Spliterator<?> values) {
        long size = values.getExactSizeIfKnown();
        System.out.print(size + "/" + values.estimateSize() + " ");
        Spliterator<?> prefix = values.trySplit();
        if (size > 1 && prefix == null) throw new AssertionError();
        if (prefix != null) {
            if (size != prefix.getExactSizeIfKnown() + values.getExactSizeIfKnown()) {
                throw new AssertionError();
            }
            prefix.forEachRemaining(x -> System.out.print(x + " "));
        }
        values.forEachRemaining(x -> System.out.print(x + " "));
        System.out.println();
    }

    public static void main(String[] args) {
        check(Stream.of("aa", "bb", "c", "dd").parallel().takeWhile(s -> s.length() == 2).spliterator());
        check(Stream.of("aa", "bb", "c", "dd").parallel().dropWhile(s -> s.length() == 2).spliterator());
        check(IntStream.range(0, 12).parallel().filter(n -> n % 2 == 0)
            .dropWhile(n -> n < 4).takeWhile(n -> n != 10).spliterator());
        check(LongStream.of(9, 8, 7, 1, 4).parallel().takeWhile(n -> n > 2).spliterator());
        check(DoubleStream.of(0, -1, 2.5, -0.0, -1).parallel().dropWhile(d -> d <= 0).spliterator());
        check(IntStream.range(0, 4).parallel().takeWhile(n -> false).spliterator());
        check(LongStream.range(0, 4).parallel().dropWhile(n -> true).spliterator());
    }
}

import java.util.Arrays;
import java.util.OptionalLong;
import java.util.PrimitiveIterator;
import java.util.stream.BaseStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class OptionalLongStreamProbe {
    public static void main(String[] args) {
        var present = OptionalLong.of(Long.MAX_VALUE);
        var absent = OptionalLong.empty();
        System.out.println("optional " + present.stream().map(n -> n + 1).findFirst()
                + " " + absent.stream().findFirst() + " " + absent.stream().sum());
        System.out.println("overflow " + LongStream.of(Long.MAX_VALUE, 1).sum()
                + " " + LongStream.of(-10, 7, -3).min() + " "
                + LongStream.of(-10, 7, -3).max() + " " + LongStream.empty().min());

        var values = new long[]{100, -5, 6, 6, 1, -400};
        var sliced = Arrays.stream(values, 1, 5);
        values[4] = 2;
        System.out.println("lazy slice " + Arrays.toString(sliced.distinct().sorted().toArray()));
        System.out.println("buffer growth " + Arrays.toString(LongStream.range(-11, 9).toArray()));
        System.out.println("ranges " + LongStream.range(-5, 3).count() + " "
                + LongStream.range(8, 3).count() + " "
                + Arrays.toString(LongStream.rangeClosed(Long.MAX_VALUE - 1, Long.MAX_VALUE).toArray())
                + " " + LongStream.rangeClosed(Long.MIN_VALUE, Long.MAX_VALUE).limit(2).sum());
        System.out.println("iterate " + Arrays.toString(LongStream.iterate(1, n -> n < 30, n -> n * 2)
                .dropWhile(n -> n < 4).takeWhile(n -> n <= 8).toArray()));
        var next = new long[]{6};
        System.out.println("generate " + LongStream.generate(() -> ++next[0]).skip(2).limit(3)
                .reduce(0, Long::sum) + " " + next[0]);
        System.out.println("reduce " + LongStream.of(4, 9, 2).reduce(Long::sum) + " "
                + LongStream.empty().reduce(Long::sum));

        var calls = new long[1];
        var found = LongStream.range(1, 100)
                .filter(n -> { calls[0]++; return n % 3 == 0; })
                .findFirst();
        System.out.println("short " + found + " " + calls[0] + " "
                + LongStream.of(1, 2).allMatch(n -> n < 3) + " "
                + LongStream.of(1, 2).noneMatch(n -> n == 8) + " "
                + LongStream.empty().anyMatch(n -> true));
        System.out.println("count " + LongStream.range(0, 8).peek(n -> calls[0]++)
                .map(n -> n + 1).count() + " " + calls[0]);
        System.out.println("count slice " + LongStream.range(0, 8).peek(n -> calls[0]++)
                .skip(1).limit(3).count() + " " + calls[0]);
        System.out.println("reference " + LongStream.of(3, 1).boxed().toArray()[1] + " "
                + LongStream.of(9).mapToObj(n -> "n=" + n).findFirst() + " "
                + Stream.of("9", "-2").mapToLong(Long::parseLong).sum());
        var collected = LongStream.of(30, 40).collect(
                () -> new long[1], (array, n) -> array[0] += n, (left, right) -> left[0] += right[0]);
        System.out.println("collect " + collected[0]);

        PrimitiveIterator.OfLong cursor = LongStream.of(6, 7, 8).iterator();
        System.out.println("cursor " + cursor.hasNext() + " " + cursor.hasNext()
                + " " + cursor.nextLong() + " " + cursor.next());
        cursor.forEachRemaining((long n) -> System.out.println("remaining " + n));
        outcome("exhausted", cursor::nextLong);
        BaseStream<?, ?> base = LongStream.of(10).parallel();
        System.out.println("base " + base.isParallel() + " " + base.sequential().isParallel()
                + " " + base.iterator().next());

        var outer = LongStream.of(1, 2, 3);
        var mapped = outer.flatMap(n -> n == 1 ? null :
                LongStream.range(n * 10, n * 10 + 5).onClose(() -> System.out.println("close inner " + n)));
        System.out.println("flattened " + mapped.findFirst());
        try {
            LongStream.of(1).flatMap(n -> LongStream.of(n).onClose(() -> {
                throw new IllegalArgumentException("inner close");
            })).forEach(n -> {
                throw new IllegalStateException("terminal");
            });
        } catch (IllegalStateException failure) {
            System.out.println("suppressed " + failure.getMessage() + " "
                    + failure.getSuppressed()[0].getMessage());
        }
        outcome("reused", mapped::sum);
        outcome("linked", outer::iterator);
        var close = LongStream.of(1).onClose(() -> System.out.println("close source"));
        close.close();
        close.close();
        outcome("closed", close::findAny);
        outcome("negative limit", () -> LongStream.empty().limit(-1));
        outcome("negative skip", () -> LongStream.empty().skip(-1));
        outcome("null predicate", () -> LongStream.empty().filter(null));
        outcome("reversed range", () -> Arrays.stream(values, 3, 2));
    }

    private static void outcome(String name, Runnable action) {
        try {
            action.run();
            System.out.println(name + " accepted");
        } catch (RuntimeException error) {
            System.out.println(name + " " + error.getClass().getSimpleName());
        }
    }
}

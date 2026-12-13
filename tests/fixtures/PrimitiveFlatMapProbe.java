import java.util.Arrays;
import java.util.function.IntFunction;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class PrimitiveFlatMapProbe {
    static int pulled;

    static IntStream inner(int n) {
        System.out.println("open " + n);
        if (n == 0) return null;
        return IntStream.range(0, n).parallel().peek(i -> pulled++)
            .onClose(() -> System.out.println("close " + n));
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) {
        try (IntStream outer = IntStream.of(-1, 0, 2, 5, 8)
                .onClose(() -> System.out.println("outer"))) {
            IntStream flat = outer.flatMap(PrimitiveFlatMapProbe::inner);
            System.out.println("start");
            System.out.println(Arrays.toString(flat.limit(3).toArray()));
            System.out.println("pulled " + pulled);
        }

        System.out.println(Arrays.toString(DoubleStream.of(-0.0, 1.25, 2.5)
            .flatMap(d -> d == 1.25 ? null : DoubleStream.of(d, -d))
            .mapToLong(Double::doubleToRawLongBits).toArray()));
        System.out.println(Arrays.toString(Stream.of("aa", "b", "ccc")
            .flatMapToInt(s -> IntStream.of(-s.length(), s.length())).toArray()));
        System.out.println(Arrays.toString(Stream.of("aa", "b", "ccc")
            .flatMapToLong(s -> LongStream.of(s.length() * 3000000000L))
            .flatMap(n -> LongStream.of(n, -n)).toArray()));
        System.out.println(Arrays.toString(Stream.of("a", "", "abc")
            .flatMapToDouble(s -> s.isEmpty() ? null : DoubleStream.of(s.length() * 0.25))
            .toArray()));
        System.out.println(Stream.of("a", "b").flatMap(s -> Stream.of(s, s)).count());
        System.out.println(Stream.of("first", "later").flatMapToDouble(s ->
            DoubleStream.generate(() -> 0.25).limit(100)
                .onClose(() -> System.out.println("closed " + s)))
            .findFirst().getAsDouble());
        System.out.println(IntStream.of(1, 2)
            .flatMap(n -> IntStream.of(n, n + 1).onClose(() -> System.out.println("middle " + n)))
            .flatMap(n -> IntStream.of(n, -n).onClose(() -> System.out.println("inner " + n)))
            .findFirst().getAsInt());
        try {
            Stream.of("a").flatMapToLong(s -> LongStream.of(1, 2)
                .map(n -> { throw new IllegalStateException("source"); })
                .onClose(() -> System.out.println("failed source closed"))).sum();
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        try {
            DoubleStream.of(2).flatMap(d -> DoubleStream.of(d, d).onClose(() -> {
                throw new IllegalStateException("close");
            })).forEach(d -> { throw new IllegalArgumentException("action"); });
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage() + "/" + e.getSuppressed()[0].getMessage());
        }
        try {
            Stream.of("x").flatMapToInt(s -> IntStream.of(1, 2).onClose(() -> {
                throw new IllegalStateException("early close");
            })).findFirst();
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        try {
            IntStream.of(2).flatMap((IntFunction) (n -> DoubleStream.of(n))).sum();
        } catch (ClassCastException e) {
            System.out.println("wrong stream");
        }
        try {
            Stream.empty().flatMapToLong(null);
        } catch (NullPointerException e) {
            System.out.println("null mapper");
        }
    }
}

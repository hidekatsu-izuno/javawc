import java.util.Arrays;
import java.util.stream.*;

public class MapMultiFlatProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        int first = Stream.of("a", "b").<String>mapMulti((s, out) -> {
            trace.append('[');
            out.accept(s);
            trace.append('/');
            out.accept("z");
            trace.append(']');
        }).flatMap(s -> {
            trace.append(s);
            return Stream.of(1, 2, 3).peek(trace::append).onClose(() -> trace.append('!'));
        }).findFirst().get();
        System.out.println(trace + "/" + first);

        StringBuilder close = new StringBuilder();
        int sum = IntStream.of(1, 2).mapMulti((i, out) -> {
            close.append('(');
            try {
                out.accept(-i);
            } catch (IllegalArgumentException e) {
                close.append(e.getMessage()).append(e.getSuppressed()[0].getMessage());
                out.accept(i);
            }
            close.append(')');
        }).flatMap(i -> IntStream.of(i, i + 1).onClose(() -> {
            close.append('c');
            if (i < 0) throw new IllegalStateException("close");
        })).map(n -> {
            if (n < 0) throw new IllegalArgumentException("map");
            return n;
        }).sum();
        System.out.println(close + "/" + sum);

        StringBuilder limit = new StringBuilder();
        int[] ints = IntStream.of(1, 2).mapMulti((i, out) -> {
            limit.append('[');
            out.accept(i);
            limit.append('/');
            out.accept(9);
            limit.append(']');
        }).flatMap(i -> {
            limit.append('m').append(i);
            return IntStream.of(3, 4, 5).peek(limit::append).onClose(() -> limit.append('!'));
        }).limit(1).toArray();
        System.out.println(limit + Arrays.toString(ints));

        long[] longs = LongStream.of(1, 2).mapMulti((n, out) -> out.accept(n))
            .limit(1).flatMap(n -> LongStream.of(n, n + 1, n + 2)).toArray();
        System.out.println(Arrays.toString(longs));
        double[] doubles = DoubleStream.of(1.5, 2.5).mapMulti((d, out) -> out.accept(d))
            .flatMap(d -> DoubleStream.of(d, -d)).takeWhile(d -> d > -2).toArray();
        System.out.println(Arrays.toString(doubles));

        StringBuilder nested = new StringBuilder();
        long count = Stream.of("a", "bb").<String>mapMulti((s, out) -> {
            nested.append('[');
            out.accept(null);
            out.accept(s);
            nested.append(']');
        }).flatMapToInt(s -> s == null ? null : IntStream.of(s.length(), 9)
            .onClose(() -> nested.append('c')))
            .mapMulti((i, out) -> { nested.append(i); out.accept(i); }).count();
        System.out.println(nested + "/" + count);

        System.out.println(Stream.of("a", "bb").<String>mapMulti((s, out) -> out.accept(s))
            .flatMapToLong(s -> LongStream.of(s.length(), 10)).sum());
        System.out.println(Stream.of("a", "bb").<String>mapMulti((s, out) -> out.accept(s))
            .flatMapToDouble(s -> DoubleStream.of(s.length(), 0.5)).sum());

        StringBuilder failure = new StringBuilder();
        Stream.of("x").<String>mapMulti((s, out) -> {
            try {
                out.accept(s);
            } catch (IllegalStateException e) {
                failure.append(e.getMessage());
                out.accept("ok");
            }
        }).flatMap(s -> Stream.of(s).onClose(() -> {
            if (s.equals("x")) throw new IllegalStateException("closed");
        })).forEach(failure::append);
        System.out.println(failure);

        IllegalStateException shared = new IllegalStateException("shared");
        try {
            IntStream.of(1).mapMulti((i, out) -> out.accept(i))
                .flatMap(i -> IntStream.of(i).onClose(() -> { throw shared; }))
                .map(i -> { throw shared; }).sum();
            throw new AssertionError("same failure");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getSimpleName() + "/" + (e.getCause() == shared)
                + "/" + shared.getSuppressed().length);
        }
    }
}

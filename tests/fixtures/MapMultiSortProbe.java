import java.util.Arrays;
import java.util.stream.*;

public class MapMultiSortProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        String first = Stream.of("b", "a", "c").<String>mapMulti((s, out) -> {
            trace.append('[');
            try {
                out.accept("!");
            } catch (IllegalArgumentException e) {
                trace.append('/');
                out.accept(s);
            }
            trace.append(']');
        }).peek(s -> {
            trace.append(s);
            if ("!".equals(s)) throw new IllegalArgumentException();
        }).sorted().peek(s -> trace.append('=').append(s)).findFirst().get();
        System.out.println(trace + "/" + first);

        StringBuilder compare = new StringBuilder();
        try {
            Stream.of("x", "y").<String>mapMulti((s, out) -> {
                compare.append(s);
                try {
                    out.accept(s);
                } catch (IllegalStateException e) {
                    compare.append("inner");
                }
            }).sorted((a, b) -> {
                compare.append("compare");
                throw new IllegalStateException();
            }).toArray();
        } catch (IllegalStateException e) {
            compare.append("outer");
        }
        System.out.println(compare);

        StringBuilder downstream = new StringBuilder();
        try {
            IntStream.of(3, 2, 1).mapMulti((i, out) -> {
                downstream.append(i);
                try {
                    out.accept(i);
                } catch (IllegalStateException e) {
                    downstream.append("inner");
                }
            }).sorted().forEach(i -> {
                downstream.append('=').append(i);
                throw new IllegalStateException();
            });
        } catch (IllegalStateException e) {
            downstream.append("outer");
        }
        System.out.println(downstream);

        StringBuilder ints = new StringBuilder();
        int[] sorted = IntStream.of(2, 1, 3).mapMulti((n, out) -> {
            ints.append('[');
            out.accept(n);
            out.accept(-n);
            ints.append(']');
        }).peek(ints::append).sorted().mapMulti((n, out) -> {
            ints.append('(').append(n).append(')');
            out.accept(n);
        }).limit(3).toArray();
        System.out.println(ints + Arrays.toString(sorted));

        long[] longs = LongStream.of(2, 1).mapMulti((n, out) -> {
            try {
                out.accept(-n);
            } catch (IllegalArgumentException e) {
                out.accept(5000000000L + n);
            }
        }).map(n -> {
            if (n < 0) throw new IllegalArgumentException();
            return n;
        }).sorted().toArray();
        System.out.println(Arrays.toString(longs));
        double[] doubles = Stream.of("aa", "b").mapMultiToInt((s, out) -> out.accept(s.length()))
            .asDoubleStream().mapMulti((d, out) -> {
                out.accept(d);
                out.accept(-d);
            }).sorted().toArray();
        System.out.println(Arrays.toString(doubles));

        StringBuilder empty = new StringBuilder();
        Stream.of("b", "a").<String>mapMulti((s, out) -> out.accept(s)).peek(empty::append)
            .sorted().limit(0).forEach(s -> empty.append("unexpected"));
        IntStream.of(4, 3).mapMulti((i, out) -> out.accept(i)).peek(empty::append)
            .sorted().limit(0).forEach(i -> empty.append("unexpected"));
        LongStream.of(6, 5).mapMulti((n, out) -> out.accept(n)).peek(empty::append)
            .sorted().limit(0).forEach(n -> empty.append("unexpected"));
        DoubleStream.of(8, 7).mapMulti((d, out) -> out.accept(d)).peek(empty::append)
            .sorted().limit(0).forEach(d -> empty.append("unexpected"));
        System.out.println(empty);
    }
}

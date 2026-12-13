import java.util.DoubleSummaryStatistics;
import java.util.IntSummaryStatistics;
import java.util.LongSummaryStatistics;
import java.util.stream.*;

public class MapMultiDistinctProbe {
    static IntStream ints() {
        return IntStream.of(1, 2, 1).mapMulti((i, out) -> {
            out.accept(i);
            out.accept(-i);
        }).distinct();
    }

    static LongStream longs() {
        return Stream.of("a", "ab", "abc").mapMultiToLong((s, out) -> {
            out.accept(5000000000L + s.length());
            out.accept(5000000000L);
        }).distinct();
    }

    static DoubleStream doubles() {
        return DoubleStream.of(0.0, -0.0, 1.5, 1.5).mapMulti((d, out) -> {
            out.accept(d);
            out.accept(0.0);
        }).distinct();
    }

    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        long count = Stream.of("a", "a", "b").<String>mapMulti((s, out) -> {
            trace.append('[');
            out.accept(null);
            try {
                out.accept(s);
            } catch (IllegalArgumentException e) {
                trace.append('!');
                out.accept(s);
            }
            trace.append(']');
        }).distinct().peek(s -> {
            trace.append(s);
            if ("a".equals(s)) throw new IllegalArgumentException();
        }).count();
        System.out.println(trace + "/" + count);

        StringBuilder retry = new StringBuilder();
        int sum = IntStream.of(2, 3, 4).mapMulti((i, out) -> {
            retry.append('(');
            try {
                out.accept(-i);
            } catch (IllegalArgumentException e) {
                out.accept(i);
            }
            retry.append(')');
        }).distinct().map(i -> {
            if (i < 0) throw new IllegalArgumentException();
            return i;
        }).limit(2).sum();
        System.out.println(retry + "/" + sum);
        System.out.println(ints().map(Math::abs).distinct().asLongStream().distinct().count());
        System.out.println(ints().min().getAsInt());
        System.out.println(ints().max().getAsInt());
        System.out.println(ints().average().getAsDouble());
        IntSummaryStatistics is = ints().summaryStatistics();
        System.out.println(is.getCount() + "/" + is.getSum());
        System.out.println(IntStream.of(Integer.MAX_VALUE, 1).mapMulti((n, out) -> out.accept(n)).sum());

        System.out.println(longs().sum());
        System.out.println(longs().min().getAsLong());
        System.out.println(longs().max().getAsLong());
        System.out.println(longs().average().getAsDouble());
        LongSummaryStatistics ls = longs().summaryStatistics();
        System.out.println(ls.getCount() + "/" + ls.getSum());

        System.out.println(doubles().count());
        System.out.println(Double.doubleToRawLongBits(doubles().min().getAsDouble()));
        System.out.println(doubles().max().getAsDouble());
        System.out.println(doubles().average().getAsDouble());
        DoubleSummaryStatistics ds = doubles().summaryStatistics();
        System.out.println(ds.getCount() + "/" + ds.getSum());
        DoubleStream.of(1.0).mapMulti((d, out) -> {
            out.accept(Double.longBitsToDouble(0x7ff8000000000001L));
            out.accept(Double.longBitsToDouble(0x7ff8000000000002L));
            out.accept(0.0);
            out.accept(-0.0);
        }).distinct().forEachOrdered(d -> System.out.println(Double.doubleToRawLongBits(d)));
        System.out.println(DoubleStream.of(1e16, 1, 1, -1e16).mapMulti((d, out) -> out.accept(d)).sum());
        System.out.println(doubles().filter(d -> false).average().isPresent());
        System.out.println(longs().filter(n -> false).max().isPresent());
        System.out.println(ints().filter(i -> false).min().isPresent());
        System.out.println(Stream.of("a", "b", "a").distinct().count());
        System.out.println(IntStream.of(1, 1, 2).distinct().sum());
    }
}

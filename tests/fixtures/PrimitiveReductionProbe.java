import java.util.IntSummaryStatistics;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;

public class PrimitiveReductionProbe {
    static void print(IntSummaryStatistics stats) {
        System.out.println(stats.getCount() + "/" + stats.getSum() + "/" + stats.getMin()
            + "/" + stats.getMax() + "/" + stats.getAverage());
    }

    public static void main(String[] args) {
        System.out.println(IntStream.empty().reduce(13, (x, y) -> x - y));
        System.out.println(IntStream.empty().reduce((x, y) -> x - y).isPresent());
        System.out.println(IntStream.of(7, 4, 1).reduce((x, y) -> x - y).getAsInt());
        System.out.println(IntStream.of(Integer.MAX_VALUE, 1).reduce(0, Integer::sum));
        System.out.println(IntStream.of(7).reduce((x, y) -> { throw new AssertionError(); }).getAsInt());
        System.out.println(DoubleStream.of(2.5, 2).reduce(1.0, (x, y) -> x - y));
        System.out.println(DoubleStream.of(-1.25, 2).reduce((x, y) -> x * y).getAsDouble());
        System.out.println(IntStream.empty().average().isPresent());
        System.out.println(IntStream.of(Integer.MAX_VALUE, Integer.MAX_VALUE, -1).average().getAsDouble());
        print(IntStream.empty().summaryStatistics());
        IntSummaryStatistics stats = IntStream.of(Integer.MAX_VALUE, 2, -1).summaryStatistics();
        print(stats);
        IntSummaryStatistics extra = IntStream.range(-4, 2).collect(
            IntSummaryStatistics::new, IntSummaryStatistics::accept, IntSummaryStatistics::combine);
        print(extra);
        stats.combine(extra);
        stats.combine(stats);
        print(stats);
        System.out.println(extra);
        long[] longs = LongStream.of(5, 2).collect(() -> new long[1],
            (a, n) -> a[0] += n, (a, b) -> a[0] += b[0]);
        System.out.println(longs[0]);
        double[] values = DoubleStream.of(1.5, -2.75, 4.5).collect(
            () -> new double[]{10}, (a, n) -> a[0] -= n,
            (a, b) -> { throw new AssertionError(); });
        System.out.println(values[0]);
        IntStream source = IntStream.of(41, 1);
        try {
            source.reduce(0, null);
        } catch (NullPointerException expected) {
            System.out.println(source.sum());
        }
        try {
            DoubleStream.empty().collect(() -> new int[1], (a, n) -> a[0]++, null);
        } catch (NullPointerException expected) {
            System.out.println("no combiner");
        }
        try {
            IntStream.of(1, 2).collect(() -> new int[1], (a, n) -> {
                throw new IllegalArgumentException("accumulator");
            }, (a, b) -> {});
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

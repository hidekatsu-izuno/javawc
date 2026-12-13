import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class MapMultiReduceProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        int result = IntStream.of(2, 3, 4).mapMulti((n, out) -> {
            trace.append('[').append(n);
            out.accept(n);
            try {
                out.accept(-1);
            } catch (IllegalStateException e) {
                trace.append("retry");
                out.accept(1);
            }
            trace.append(']');
        }).limit(6).reduce(10, (a, b) -> {
            trace.append('(').append(a).append(',').append(b).append(')');
            if (b < 0) throw new IllegalStateException();
            return a + b;
        });
        System.out.println(trace + "/" + result);

        System.out.println(IntStream.of(4, 6).mapMulti((i, out) -> out.accept(i))
            .reduce((a, b) -> a * b).getAsInt());
        System.out.println(LongStream.of(7, 8).mapMulti((n, out) -> {
            out.accept(n);
            out.accept(2 * n);
        }).reduce(Long::sum).getAsLong());
        System.out.println(Stream.of("a", "bb").mapMultiToLong((s, out) -> out.accept(s.length()))
            .reduce(5000000000L, Long::sum));
        System.out.println(DoubleStream.of(0.5, 2.5).mapMulti((d, out) -> out.accept(d))
            .reduce(1.25, (a, b) -> a + b));
        System.out.println(Double.doubleToRawLongBits(IntStream.of(1).mapMulti((i, out) -> out.accept(i))
            .mapToDouble(i -> -0.0).reduce(Double::sum).getAsDouble()));
        System.out.println(LongStream.of(1).mapMulti((n, out) -> {}).reduce(Long::sum).isPresent());
        System.out.println(DoubleStream.of(1).mapMulti((d, out) -> {}).reduce(4.5, Double::sum));

        StringBuilder log = new StringBuilder();
        String word = Stream.of("a", "b").<String>mapMulti((s, out) -> {
            log.append('[');
            out.accept(s);
            out.accept("!");
            log.append(']');
        }).reduce((a, b) -> {
            log.append(a).append('+').append(b);
            return a + b;
        }).get();
        System.out.println(log + "/" + word);
        System.out.println(Stream.of("a").<String>mapMulti((s, out) -> out.accept(s))
            .reduce("_", (a, b) -> a + b));
        try {
            Stream.of("x").<String>mapMulti((s, out) -> out.accept(null))
                .reduce((a, b) -> a);
        } catch (NullPointerException e) {
            System.out.println("null result");
        }
        System.out.println(Stream.of("a", "xyz").<String>mapMulti((s, out) -> out.accept(s))
            .reduce(2, (total, s) -> total + s.length(), (a, b) -> {
                throw new AssertionError("unexpected combine");
            }).intValue());
    }
}

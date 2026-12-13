import java.util.stream.*;

public class MapMultiCollectProbe {
    public static void main(String[] args) {
        CollectorOrderProbe collector = new CollectorOrderProbe();
        String result = Stream.of("x", "y", "z").<String>mapMulti((s, out) -> {
            collector.trace.append('[');
            out.accept(s);
            try {
                out.accept("!");
            } catch (IllegalStateException e) {
                collector.trace.append('/');
                out.accept("ok");
            }
            collector.trace.append(']');
        }).limit(6).collect(collector);
        System.out.println(result);
        System.out.println(collector.trace);

        StringBuilder trace = new StringBuilder();
        StringBuilder numbers = IntStream.of(1, 2).mapMulti((n, out) -> {
            trace.append('(');
            out.accept(n);
            out.accept(-n);
            trace.append(')');
        }).collect(StringBuilder::new, (b, i) -> {
            trace.append(i);
            b.append(i);
        }, (a, b) -> { throw new AssertionError(); });
        System.out.println(numbers + "/" + trace);
        StringBuilder longs = Stream.of("a").mapMultiToLong((s, out) -> {
            try {
                out.accept(-1);
            } catch (IllegalArgumentException e) {
                out.accept(5000000000L);
            }
        }).collect(StringBuilder::new, (b, n) -> {
            if (n < 0) throw new IllegalArgumentException();
            b.append(n);
        }, (a, b) -> a.append(b));
        System.out.println(longs);
        StringBuilder doubles = LongStream.of(1, 2).mapMulti((n, out) -> out.accept(n))
            .asDoubleStream().collect(StringBuilder::new, (b, d) -> b.append(d), (a, b) -> a.append(b));
        System.out.println(doubles);
        StringBuilder refs = DoubleStream.of(0.5).mapMulti((d, out) -> {
            out.accept(d);
            out.accept(-d);
        }).boxed().collect(StringBuilder::new, (b, d) -> b.append(d.doubleValue()), (a, b) -> a.append(b));
        System.out.println(refs);
        System.out.println(Stream.of("a").<String>mapMulti((s, out) -> {})
            .collect(Collectors.toList()).size());
    }
}

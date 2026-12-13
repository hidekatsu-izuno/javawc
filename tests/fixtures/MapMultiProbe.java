import java.util.Arrays;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.Stream;

public class MapMultiProbe {
    public static void main(String[] args) {
        System.out.println(Arrays.toString(Stream.of("one", "", "two").<String>mapMulti((s, out) -> {
            if (!s.isEmpty()) {
                out.accept(s);
                out.accept(null);
            }
        }).toArray()));
        System.out.println(Arrays.toString(Stream.of("A", "", "xyz")
            .mapMultiToInt((s, out) -> s.chars().forEach(out)).toArray()));
        System.out.println(Arrays.toString(Stream.of("a", "bb")
            .mapMultiToLong((s, out) -> {
                out.accept(Long.MAX_VALUE - s.length());
                out.accept(-s.length());
            }).toArray()));
        System.out.println(Arrays.toString(Stream.of("a", "bb")
            .mapMultiToDouble((s, out) -> out.accept(s.length() * 0.25)).toArray()));
        IntStream.IntMapMultiConsumer batch = (n, out) -> {
            for (int i = 0; i < n; i++) out.accept(-i);
        };
        System.out.println(Arrays.toString(IntStream.of(0, 20, 1).mapMulti(batch).toArray()));
        System.out.println(Arrays.toString(DoubleStream.of(-0.0, Double.longBitsToDouble(0x7ff8000000000042L))
            .mapMulti((v, out) -> { out.accept(v); out.accept(0.5); })
            .mapToLong(Double::doubleToRawLongBits).toArray()));

        StringBuilder trace = new StringBuilder();
        Stream.of("x", "y").<String>mapMulti((s, out) -> {
            trace.append('[');
            out.accept(s);
            trace.append(']');
        }).forEachOrdered(trace::append);
        Stream.of("abc").mapMultiToLong((s, out) -> {
            trace.append('(');
            out.accept(s.length());
            trace.append(')');
        }).forEach(trace::append);
        IntStream.of(1, 2).mapMulti((i, out) -> {
            try {
                out.accept(i);
            } catch (IllegalStateException e) {
                trace.append(e.getMessage());
            }
        }).forEach(i -> { throw new IllegalStateException("!" + i); });
        DoubleStream.of(1.25).mapMulti((v, out) -> {
            trace.append('{');
            out.accept(v);
            trace.append('}');
        }).forEachOrdered(trace::append);
        Stream.of("ab").mapMultiToInt((s, out) -> {
            trace.append('[');
            out.accept(-s.length());
            trace.append(']');
        }).forEachOrdered(trace::append);
        Stream.of("ab").mapMultiToDouble((s, out) -> {
            trace.append('[');
            out.accept(-s.length() * 0.5);
            trace.append(']');
        }).forEachOrdered(trace::append);
        System.out.println(trace);

        System.out.println(IntStream.of(3, 4).mapMulti((v, out) -> {
            System.out.println("mapper " + v);
            out.accept(v);
            out.accept(-v);
        }).findFirst().getAsInt());
        StringBuilder calls = new StringBuilder();
        boolean any = Stream.of("x", "y").<String>mapMulti((s, out) -> {
            calls.append('[');
            out.accept(s);
            out.accept("ignored");
            calls.append(']');
        }).anyMatch(s -> {
            calls.append(s);
            return true;
        });
        boolean all = IntStream.of(1, 2).mapMulti((n, out) -> {
            calls.append('(');
            out.accept(n);
            out.accept(-n);
            out.accept(99);
            calls.append(')');
        }).allMatch(n -> {
            calls.append(n);
            return n > 0;
        });
        boolean none = DoubleStream.of(2.5, 3.5).mapMulti((n, out) -> {
            calls.append('{');
            out.accept(n);
            out.accept(-n);
            calls.append('}');
        }).noneMatch(n -> {
            calls.append(n);
            return n > 0;
        });
        System.out.println(calls + "/" + any + "/" + all + "/" + none);

        boolean recovered = Stream.of("a", "b").mapMultiToInt((s, out) -> {
            try {
                out.accept(-1);
            } catch (IllegalArgumentException expected) {
                System.out.println("retry " + s);
                out.accept(3);
            }
        }).anyMatch(n -> {
            if (n < 0) throw new IllegalArgumentException("negative");
            return n == 3;
        });
        System.out.println(recovered);
        System.out.println(Stream.of("a").mapMultiToLong((s, out) -> {
            out.accept(Long.MIN_VALUE);
            out.accept(0);
        }).findAny().getAsLong());
        System.out.println(Double.doubleToRawLongBits(Stream.of("a").mapMultiToDouble((s, out) -> {
            out.accept(-0.0);
            out.accept(0.0);
        }).findFirst().getAsDouble()));
        System.out.println(Stream.of("first", "last").<String>mapMulti((s, out) -> {
            out.accept(s);
            out.accept("extra");
        }).findAny().get());
        System.out.println(Stream.of(1).mapMulti((n, out) -> {}).findFirst().isPresent());
        System.out.println(DoubleStream.of(1).mapMulti((v, out) -> {}).findAny().isPresent());
        System.out.println(Stream.of("x").mapMultiToLong((s, out) -> {}).allMatch(n -> false));
        System.out.println(IntStream.of(2).mapMulti((v, out) -> {}).noneMatch(n -> true));
        try {
            Stream.of("one").mapMulti((s, out) -> {
                out.accept(null);
                System.out.println("after null");
            }).findFirst();
        } catch (NullPointerException expected) {
            System.out.println("null first");
        }
        try {
            Stream.of("x").mapMultiToDouble(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}

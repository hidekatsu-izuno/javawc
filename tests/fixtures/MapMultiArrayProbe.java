import java.util.Arrays;
import java.util.List;
import java.util.stream.*;

public class MapMultiArrayProbe {
    static Stream<String> words(StringBuilder trace) {
        return Stream.of("one", "two", "three").<String>mapMulti((s, out) -> {
            trace.append('[');
            out.accept(s);
            try {
                out.accept("!");
            } catch (IllegalArgumentException ex) {
                trace.append('/');
                out.accept(null);
            }
            trace.append(']');
        }).peek(s -> {
            trace.append(s);
            if ("!".equals(s)) throw new IllegalArgumentException();
        });
    }

    static void checkArrayErrors() {
        StringBuilder trace = new StringBuilder();
        try {
            Stream.of("a", "b").<Object>mapMulti((s, out) -> {
                try {
                    out.accept(Integer.valueOf(5));
                } catch (ArrayStoreException e) {
                    trace.append("inner");
                }
                trace.append(s);
            }).toArray(n -> {
                trace.append(n);
                return new String[n];
            });
        } catch (ArrayStoreException e) {
            trace.append("outer");
        }
        System.out.println(trace);
        try {
            Stream.of("a").<String>mapMulti((s, out) -> {
                try {
                    out.accept(s);
                } catch (IllegalArgumentException e) {
                    trace.append("inner");
                }
                trace.append("done");
            }).toArray(n -> { throw new IllegalArgumentException(); });
        } catch (IllegalArgumentException e) {
            trace.append("outer");
        }
        System.out.println(trace);
    }

    public static void main(String[] args) {
        checkArrayErrors();
        StringBuilder typed = new StringBuilder();
        String[] values = words(typed).limit(6).toArray(n -> {
            typed.append('G').append(n);
            return new String[n];
        });
        System.out.println(typed);
        System.out.println(values.getClass().getName() + Arrays.toString(values));

        StringBuilder objects = new StringBuilder();
        Object[] plain = words(objects).distinct().toArray();
        System.out.println(objects);
        System.out.println(plain.getClass().getName() + Arrays.toString(plain));
        StringBuilder listTrace = new StringBuilder();
        List<String> list = words(listTrace).toList();
        System.out.println(listTrace);
        System.out.println(list.size() + "/" + list.get(1));
        try {
            list.add("extra");
        } catch (UnsupportedOperationException ex) {
            System.out.println("immutable");
        }

        for (int size : new int[] {0, 1, 7, 8, 9, 16, 19}) {
            int[] ints = IntStream.of(size).mapMulti((n, out) -> {
                for (int i = 0; i < n; i++) out.accept(i);
            }).map(i -> -i).toArray();
            System.out.println(Arrays.toString(ints));
        }

        StringBuilder trace = new StringBuilder();
        long[] longs = LongStream.of(1, 2).mapMulti((n, out) -> {
            trace.append('(');
            try {
                out.accept(-n);
            } catch (IllegalStateException e) {
                out.accept(n);
            }
            trace.append(')');
        }).map(n -> {
            trace.append(n);
            if (n < 0) throw new IllegalStateException();
            return 5000000000L + n;
        }).toArray();
        System.out.println(trace + Arrays.toString(longs));
        double[] doubles = Stream.of("x").mapMultiToDouble((s, out) -> {
            out.accept(-0.0);
            out.accept(Double.longBitsToDouble(0x7ff8000000000001L));
        }).toArray();
        for (double d : doubles) System.out.println(Double.doubleToRawLongBits(d));
        System.out.println(DoubleStream.of(1).mapMulti((d, out) -> {}).toArray().length);
        System.out.println(LongStream.of(1).mapMulti((n, out) -> {}).toArray().length);
        System.out.println(Arrays.toString(DoubleStream.of(1.5, 2.5)
            .mapMulti((d, out) -> out.accept(d)).mapToInt(d -> (int)d).toArray()));
    }
}

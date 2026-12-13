import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.PrimitiveIterator;
import java.util.stream.*;

public class MapMultiIteratorProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        Iterator<String> it = Stream.of("", "a", "b", "c").<String>mapMulti((s, out) -> {
            trace.append('[').append(s);
            if (!s.isEmpty()) {
                out.accept(s);
                out.accept(null);
                out.accept(s);
            }
            trace.append(']');
        }).distinct().peek(s -> trace.append('/').append(s)).limit(3).iterator();
        System.out.println("created " + trace);
        System.out.println(it.hasNext() + "/" + it.hasNext() + "/" + trace);
        System.out.println(it.next() + "/" + trace);
        System.out.println(it.next() + "/" + trace);
        System.out.println(it.next() + "/" + trace);
        System.out.println(it.hasNext() + "/" + trace);
        try {
            it.next();
        } catch (NoSuchElementException e) {
            System.out.println("end");
        }

        StringBuilder recovered = new StringBuilder();
        PrimitiveIterator.OfInt ints = IntStream.of(1, 2).mapMulti((n, out) -> {
            recovered.append('(');
            try {
                out.accept(-n);
            } catch (IllegalArgumentException e) {
                recovered.append('!');
                out.accept(n);
                out.accept(n + 10);
            }
            recovered.append(')');
        }).map(n -> {
            recovered.append(n);
            if (n < 0) throw new IllegalArgumentException();
            return n * 2;
        }).iterator();
        while (ints.hasNext()) System.out.println(ints.nextInt() + "/" + recovered);

        PrimitiveIterator.OfLong longs = Stream.of("a", "abc").mapMultiToInt((s, out) -> {
            out.accept(s.length());
            out.accept(0);
        }).asLongStream().mapMulti((n, out) -> {
            if (n != 0) out.accept(n + 5000000000L);
        }).iterator();
        System.out.println(longs.nextLong());
        longs.forEachRemaining((long n) -> System.out.println(n));
        PrimitiveIterator.OfDouble doubles = DoubleStream.of(-0.0, 1.0).mapMulti((d, out) -> {
            out.accept(d);
            out.accept(-d);
        }).iterator();
        while (doubles.hasNext()) System.out.println(Double.doubleToRawLongBits(doubles.nextDouble()));

        PrimitiveIterator.OfInt retry = IntStream.of(1, 2).mapMulti((i, out) -> {
            out.accept(i * 10);
            out.accept(i * 10 + 1);
            if (i == 1) throw new IllegalStateException();
        }).iterator();
        try {
            retry.hasNext();
        } catch (IllegalStateException e) {
            System.out.println("failed");
        }
        while (retry.hasNext()) System.out.println(retry.nextInt());

        StringBuilder bounded = new StringBuilder();
        PrimitiveIterator.OfLong generated = LongStream.iterate(0, n -> n + 1)
            .mapMulti((n, out) -> {
                bounded.append(n);
                for (int i = 0; i < 12; i++) out.accept(n * 100 + i);
            }).skip(10).limit(4).iterator();
        while (generated.hasNext()) System.out.println(generated.nextLong() + "/" + bounded);
    }
}

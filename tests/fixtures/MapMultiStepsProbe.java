import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class MapMultiStepsProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        boolean result = IntStream.of(1, 2).mapMulti((i, out) -> {
            trace.append('[');
            out.accept(i);
            trace.append('/');
            out.accept(-i);
            out.accept(4);
            trace.append(']');
        }).map(i -> {
            trace.append('m').append(i);
            return i * 2;
        }).filter(i -> {
            trace.append('f').append(i);
            return i > 0;
        }).peek(i -> trace.append('p').append(i)).anyMatch(i -> {
            trace.append('t').append(i);
            return i == 2;
        });
        System.out.println(trace + "/" + result);

        StringBuilder words = new StringBuilder();
        Stream.of("a", "b").<String>mapMulti((s, out) -> {
            words.append('(');
            out.accept(null);
            out.accept(s);
            words.append(')');
        }).filter(s -> s != null).map(s -> s + "1").map(s -> s + "2")
            .peek(s -> words.append(s)).forEachOrdered(s -> words.append('=').append(s));
        System.out.println(words);

        StringBuilder recovered = new StringBuilder();
        Stream.of("a", "bb").mapMultiToLong((s, out) -> {
            try {
                out.accept(-1);
            } catch (IllegalArgumentException e) {
                recovered.append(e.getMessage());
                out.accept(s.length());
            }
        }).map(n -> {
            if (n < 0) throw new IllegalArgumentException("retry");
            return 10 * n;
        }).forEach(recovered::append);
        System.out.println(recovered);

        StringBuilder longs = new StringBuilder();
        long first = LongStream.of(2, 3).mapMulti((n, out) -> {
            longs.append('[');
            out.accept(n);
            out.accept(n + 1);
            longs.append(']');
        }).peek(longs::append).map(n -> -n).findFirst().getAsLong();
        System.out.println(longs + "/" + first);

        DoubleStream.of(-0.0, 1.5).mapMulti((d, out) -> {
            try {
                out.accept(d);
            } catch (IllegalStateException e) {
                out.accept(3.5);
            }
        }).peek(d -> {
            if (d == 1.5) throw new IllegalStateException();
        }).map(d -> d * 2).forEach(d -> System.out.println(Double.doubleToRawLongBits(d)));

        System.out.println(Stream.of("a", "xyz").mapMultiToInt((s, out) -> out.accept(s.length()))
            .map(i -> i * 2).filter(i -> i > 2).findAny().getAsInt());
        System.out.println(Stream.of("xyz").mapMultiToDouble((s, out) -> out.accept(s.length()))
            .filter(d -> d < 2).noneMatch(d -> true));
        System.out.println(Stream.of(1, 2).flatMap(i -> Stream.of(i, -i))
            .filter(i -> i > 0).map(i -> 2 * i).allMatch(i -> i > 0));
        System.out.println(IntStream.of(1, 3).map(i -> i + 2).filter(i -> i > 2).findFirst().getAsInt());
        StringBuilder slice = new StringBuilder();
        boolean found = IntStream.of(7, 8, 9).mapMulti((n, out) -> {
            slice.append('[').append(n);
            out.accept(0);
            out.accept(1);
            out.accept(2);
            slice.append(']');
        }).peek(n -> slice.append('p').append(n))
            .skip(2).limit(2).peek(n -> slice.append('x').append(n)).anyMatch(n -> n > 10);
        System.out.println(slice + "/" + found);
        StringBuilder whileTrace = new StringBuilder();
        DoubleStream.of(1.0, 2.0).mapMulti((d, out) -> {
            whileTrace.append('(');
            out.accept(-d);
            out.accept(d);
            out.accept(2 * d);
            out.accept(0.0);
            whileTrace.append(')');
        }).dropWhile(d -> {
            whileTrace.append('d').append(d);
            return d < 0;
        }).takeWhile(d -> {
            whileTrace.append('t').append(d);
            return d < 2;
        }).forEachOrdered(d -> whileTrace.append('=').append(d));
        System.out.println(whileTrace);
        System.out.println(Stream.of("a", "b").<String>mapMulti((s, out) -> {
            System.out.println("input " + s);
            out.accept(s);
            out.accept("extra");
        }).limit(1).filter(s -> false).findFirst().isPresent());
        System.out.println(LongStream.of(1, 2).mapMulti((n, out) -> {
            throw new AssertionError("unexpected input");
        }).limit(0).findFirst().isPresent());
        System.out.println(Stream.of("x").mapMultiToLong((s, out) -> {
            out.accept(-1);
            out.accept(5);
        }).takeWhile(n -> n >= 0).allMatch(n -> false));

        StringBuilder converted = new StringBuilder();
        String firstWord = Stream.of("xyz", "a").<String>mapMulti((s, out) -> {
            converted.append('[');
            out.accept(s);
            converted.append('/');
            out.accept("zz");
            converted.append(']');
        }).mapToInt(String::length).mapToLong(i -> -i).mapToDouble(n -> n * 0.5)
            .mapToObj(d -> "v" + d).peek(converted::append).findFirst().get();
        System.out.println(converted + "/" + firstWord);

        StringBuilder retry = new StringBuilder();
        IntStream.of(-2, -3).mapMulti((i, out) -> {
            try {
                out.accept(i);
            } catch (IllegalArgumentException e) {
                retry.append(e.getMessage());
                out.accept(-i);
            }
        }).asLongStream().asDoubleStream().mapToInt(d -> {
            if (d < 0) throw new IllegalArgumentException("again");
            return (int)d;
        }).boxed().forEach(i -> retry.append(i.intValue()));
        System.out.println(retry);

        StringBuilder stopped = new StringBuilder();
        boolean matched = DoubleStream.of(-0.0, 1.5, 2.5).mapMulti((d, out) -> {
            stopped.append('[');
            out.accept(d);
            out.accept(0.0);
            stopped.append(']');
        }).mapToLong(Double::doubleToRawLongBits).limit(2).boxed()
            .peek(n -> stopped.append(n.longValue())).mapToDouble(n -> n.doubleValue())
            .anyMatch(d -> d > 0);
        System.out.println(stopped + "/" + matched);

        LongStream.of(1, 2).mapMulti((n, out) -> out.accept(n))
            .mapToInt(n -> (int)n).asDoubleStream().boxed()
            .mapToLong(d -> d.longValue()).mapToObj(n -> "x" + n)
            .mapToInt(String::length).mapToDouble(i -> i + 0.5)
            .mapToInt(d -> (int)d).mapToObj(i -> "y" + i)
            .forEachOrdered(System.out::println);
    }
}

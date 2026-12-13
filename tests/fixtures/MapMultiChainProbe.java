import java.util.Arrays;
import java.util.stream.*;

public class MapMultiChainProbe {
    public static void main(String[] args) {
        StringBuilder log = new StringBuilder();
        String first = Stream.of("a", "b").<String>mapMulti((s, out) -> {
            log.append('[').append(s);
            out.accept(s);
            log.append('/');
            out.accept("z");
            log.append(']');
        }).<String>mapMulti((s, out) -> {
            log.append('(');
            out.accept(s + "1");
            out.accept(s + "2");
            log.append(')');
        }).peek(log::append).findFirst().get();
        System.out.println(log + "/" + first);

        StringBuilder retry = new StringBuilder();
        long sum = IntStream.of(2, 3).mapMulti((n, out) -> {
            retry.append('[');
            try {
                out.accept(-n);
            } catch (IllegalArgumentException ex) {
                retry.append('!');
                out.accept(n);
            }
            retry.append(']');
        }).asLongStream().mapMulti((n, out) -> {
            retry.append(n);
            if (n < 0) throw new IllegalArgumentException();
            out.accept(n);
            out.accept(n + 10);
        }).mapMulti((n, out) -> out.accept(n * 2)).sum();
        System.out.println(retry + "/" + sum);

        StringBuilder limit = new StringBuilder();
        int[] values = Stream.of("a", "bb", "ccc").mapMultiToInt((s, out) -> {
            limit.append('[').append(s);
            out.accept(s.length());
            out.accept(-1);
            limit.append(']');
        }).mapMulti((i, out) -> {
            limit.append('(').append(i);
            if (i > 0) {
                out.accept(i);
                out.accept(i + 1);
            }
            limit.append(')');
        }).distinct().limit(3).toArray();
        System.out.println(limit + Arrays.toString(values));

        StringBuilder doubles = new StringBuilder();
        boolean matched = Stream.of("a", "bb").<String>mapMulti((s, out) -> {
            doubles.append(s);
            out.accept(s);
            out.accept("more");
        }).mapMultiToDouble((s, out) -> {
            doubles.append('(');
            out.accept(s.length());
            doubles.append(')');
        }).mapMulti((d, out) -> {
            doubles.append(d);
            out.accept(d);
            out.accept(-d);
        }).anyMatch(d -> {
            doubles.append('=').append(d);
            return d < 0;
        });
        System.out.println(doubles + "/" + matched);

        StringBuilder deep = new StringBuilder();
        Stream.of("x", "yz").<String>mapMulti((s, out) -> {
            try {
                out.accept(s);
            } catch (IllegalStateException e) {
                deep.append('!');
                out.accept("ok");
            }
        }).mapMultiToLong((s, out) -> out.accept(s.length()))
            .boxed().mapMultiToInt((n, out) -> out.accept(n.intValue()))
            .forEach(i -> {
                if (i == 1) throw new IllegalStateException();
                deep.append(i);
            });
        System.out.println(deep);

        StringBuilder closed = new StringBuilder();
        int head = Stream.of("x", "y").flatMap(s ->
            Stream.of(s, "extra").onClose(() -> closed.append(s)))
            .<String>mapMulti((s, out) -> out.accept(s))
            .mapMultiToInt((s, out) -> out.accept(s.length())).findFirst().getAsInt();
        System.out.println(closed + "/" + head);
        System.out.println(IntStream.of(1, 2).mapMulti((i, out) -> out.accept(i))
            .flatMap(i -> IntStream.of(i, -i)).mapMulti((i, out) -> out.accept(i + 1)).sum());
        System.out.println(LongStream.of(1).mapMulti((n, out) -> {
            throw new AssertionError("unexpected traversal");
        }).limit(0).mapMulti((n, out) -> out.accept(n)).count());
    }
}

import java.util.Spliterator;
import java.util.stream.*;

public class MapMultiSplitProbe {
    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        Spliterator<String> ref = Stream.of("a", "b").<String>mapMulti((s, out) -> {
            trace.append('[');
            out.accept(s);
            out.accept(s + s);
            trace.append(']');
        }).peek(s -> trace.append('/').append(s)).spliterator();
        System.out.println(ref.estimateSize() + "/" + ref.getExactSizeIfKnown());
        System.out.println(ref.trySplit() == null);
        ref.tryAdvance(s -> trace.append('+').append(s));
        System.out.println(trace + "/" + ref.estimateSize());
        ref.forEachRemaining(s -> trace.append('+').append(s));
        System.out.println(ref.tryAdvance(s -> trace.append('!')));
        System.out.println(trace);

        Spliterator.OfInt ints = IntStream.of(1, 2).mapMulti((n, out) -> {
            trace.append('(');
            out.accept(n);
            out.accept(-n);
            trace.append(')');
        }).limit(3).spliterator();
        ints.tryAdvance((int n) -> trace.append(n));
        ints.forEachRemaining((int n) -> trace.append(n));
        System.out.println(trace);

        Spliterator.OfLong longs = LongStream.of(1, 2).mapMulti((n, out) -> {
            try {
                out.accept(-n);
            } catch (IllegalArgumentException e) {
                trace.append('!');
                out.accept(n);
            }
        }).spliterator();
        longs.forEachRemaining((long n) -> {
            if (n < 0) throw new IllegalArgumentException();
            trace.append(n);
        });
        System.out.println(longs.tryAdvance((long n) -> trace.append('?')));
        System.out.println(trace);

        Spliterator.OfDouble doubles = DoubleStream.of(0.5, 1.5).mapMulti((n, out) -> {
            trace.append('{');
            out.accept(n);
            out.accept(-n);
            trace.append('}');
        }).spliterator();
        doubles.tryAdvance((double n) -> trace.append(n));
        doubles.forEachRemaining((double n) -> trace.append(n));
        System.out.println(trace);
    }
}

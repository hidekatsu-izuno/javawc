import java.util.Arrays;
import java.util.PrimitiveIterator;
import java.util.Spliterator;
import java.util.stream.LongStream;

public class LongMapMultiProbe {
    public static void main(String[] args) {
        StringBuilder calls = new StringBuilder();
        var shortStream = LongStream.rangeClosed(0, 4).mapMulti((value, sink) -> {
            calls.append(value);
            if (value > 0) {
                sink.accept(value * 10);
                sink.accept(value * 10 + 1);
            }
        });
        System.out.println("before " + calls.length());
        System.out.println("limit " + Arrays.toString(shortStream.limit(3).toArray()) + " " + calls);
        System.out.println("full " + Arrays.toString(LongStream.rangeClosed(-1, 1)
                .mapMulti((value, sink) -> {
                    if (value != 0) {
                        sink.accept(value);
                        sink.accept(-value);
                    }
                }).toArray()));

        var large = LongStream.of(0, 100, 200).mapMulti((value, sink) -> {
            for (long n = value; n < value + 50; n++) {
                sink.accept(n);
            }
        }).toArray();
        System.out.println("batches " + large.length + " " + large[49] + " " + large[50]
                + " " + large[99] + " " + large[100] + " " + large[149]);
        Spliterator.OfLong view = LongStream.range(1, 5)
                .mapMulti((value, sink) -> sink.accept(value)).spliterator();
        System.out.println("view " + view.getExactSizeIfKnown() + " " + view.characteristics());

        PrimitiveIterator.OfLong iterator = LongStream.of(6, 7).mapMulti((value, sink) -> {
            sink.accept(value);
            sink.accept(value + 10);
        }).iterator();
        System.out.println("iterator " + iterator.hasNext() + " " + iterator.hasNext()
                + " " + iterator.nextLong() + " " + iterator.nextLong() + " " + iterator.nextLong());
        System.out.println("zero " + LongStream.of(1).mapMulti((value, sink) -> {}).count());

        StringBuilder trace = new StringBuilder();
        LongStream.of(1, 2).mapMulti((value, sink) -> {
            trace.append('a');
            sink.accept(value);
            trace.append('b');
            sink.accept(-value);
            trace.append('c');
        }).forEachOrdered(trace::append);
        System.out.println("direct " + trace);
        StringBuilder caught = new StringBuilder();
        LongStream.of(1, 2).mapMulti((value, sink) -> {
            try {
                sink.accept(value);
            } catch (IllegalArgumentException expected) {
                caught.append(expected.getMessage());
            }
        }).forEach(value -> { throw new IllegalArgumentException("!" + value); });
        System.out.println("downstream exception " + caught);
        StringBuilder findTrace = new StringBuilder();
        System.out.println("direct find " + LongStream.of(3, 4).mapMulti((value, sink) -> {
            findTrace.append(value);
            sink.accept(value * 10);
            findTrace.append('!');
            sink.accept(value * 100);
        }).findFirst() + " " + findTrace);
        StringBuilder matchTrace = new StringBuilder();
        boolean any = LongStream.of(3, 4).mapMulti((value, sink) -> {
            matchTrace.append('a');
            sink.accept(value);
            matchTrace.append('b');
            sink.accept(value + 10);
            matchTrace.append('c');
        }).anyMatch(value -> {
            matchTrace.append(value);
            return value == 3;
        });
        boolean all = LongStream.of(1).mapMulti((value, sink) -> sink.accept(value)).allMatch(n -> n < 0);
        boolean none = LongStream.of(1).mapMulti((value, sink) -> sink.accept(value)).noneMatch(n -> n < 0);
        System.out.println("direct match " + any + " " + all + " " + none + " " + matchTrace);
        try {
            LongStream.of(7).mapMulti(null);
            throw new AssertionError("null mapper accepted");
        } catch (NullPointerException expected) {
            System.out.println("null mapper");
        }
    }
}

import java.util.Arrays;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.function.LongConsumer;
import java.util.stream.BaseStream;
import java.util.stream.LongStream;
import java.util.stream.StreamSupport;

public class LongSpliteratorProbe {
    private static final int SIZED_ORDERED =
            Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED;

    private static final class Source implements Spliterator.OfLong {
        private long next;
        private final long end;
        private final int flags;

        Source(long start, long end) {
            this(start, end, SIZED_ORDERED);
        }

        Source(long start, long end, int flags) {
            this.next = start;
            this.end = end;
            this.flags = flags;
        }

        public OfLong trySplit() { return null; }
        public long estimateSize() { return end - next; }
        public int characteristics() { return flags; }
        public boolean tryAdvance(LongConsumer action) {
            if (action == null) {
                throw new NullPointerException();
            }
            if (next >= end) {
                return false;
            }
            action.accept(next++);
            return true;
        }
    }

    private static String drain(Spliterator.OfLong values) {
        StringBuilder result = new StringBuilder();
        values.forEachRemaining((long value) -> result.append(value).append(','));
        return result.toString();
    }

    public static void main(String[] args) {
        Spliterator.OfLong range = LongStream.rangeClosed(10, 17).spliterator();
        System.out.println("range " + range.getExactSizeIfKnown() + " " + range.characteristics()
                + " " + range.getComparator());
        Spliterator.OfPrimitive<Long, LongConsumer, Spliterator.OfLong> erased = range;
        erased.tryAdvance((long value) -> System.out.println("first " + value));
        Spliterator.OfLong prefix = erased.trySplit();
        System.out.println("split range " + prefix.estimateSize() + " " + range.estimateSize()
                + " " + drain(prefix) + " " + drain(range));
        Spliterator.OfLong wide = LongStream.range(0, 1L << 24).spliterator();
        System.out.println("wide split " + wide.trySplit().estimateSize() + " " + wide.estimateSize());
        testRangeBoundaries();

        long[] input = {0, 1, 2, 3, 4};
        BaseStream<Long, LongStream> base = Arrays.stream(input, 1, 5);
        Spliterator<Long> array = base.spliterator();
        input[2] = 22;
        Spliterator<Long> left = array.trySplit();
        StringBuilder boxed = new StringBuilder();
        Consumer<Long> append = value -> boxed.append(value).append(',');
        left.forEachRemaining(append);
        array.forEachRemaining(append);
        System.out.println("split array " + boxed);
        System.out.println("wrapped split " + LongStream.range(0, 10)
                .filter(n -> n < 4).spliterator().trySplit());

        Spliterator.OfLong joined = LongStream.concat(LongStream.range(1, 4),
                LongStream.range(6, 8)).spliterator();
        System.out.println("concat flags " + joined.estimateSize() + " "
                + joined.hasCharacteristics(Spliterator.ORDERED | Spliterator.SIZED)
                + " " + joined.hasCharacteristics(Spliterator.SORTED));
        try {
            joined.getComparator();
        } catch (IllegalStateException expected) {
            System.out.println("concat comparator unavailable");
        }
        Spliterator.OfLong firstSource = joined.trySplit();
        System.out.println("concat prefix " + drain(firstSource) + " "
                + joined.hasCharacteristics(Spliterator.SORTED) + " " + joined.getComparator()
                + " " + drain(joined));

        StringBuilder closes = new StringBuilder();
        LongStream a = LongStream.of(3).onClose(() -> closes.append('a'));
        LongStream b = LongStream.of(4).parallel().onClose(() -> closes.append('b'));
        LongStream both = LongStream.concat(a, b);
        System.out.println("concat order " + both.isParallel() + " "
                + Arrays.toString(both.sequential().toArray()) + " " + closes.length());
        both.close();
        both.close();
        System.out.println("concat closed " + closes);
        try {
            a.sum();
        } catch (IllegalStateException expected) {
            System.out.println("input consumed");
        }

        LongStream failing = LongStream.concat(
                LongStream.empty().onClose(() -> { throw new IllegalStateException("left"); }),
                LongStream.empty().onClose(() -> { throw new IllegalArgumentException("right"); }));
        try {
            failing.close();
        } catch (IllegalStateException expected) {
            System.out.println("close errors " + expected.getMessage() + " "
                    + expected.getSuppressed()[0].getMessage());
        }
        StringBuilder inner = new StringBuilder();
        System.out.println("short concat " + LongStream.concat(LongStream.of(5)
                .flatMap(n -> LongStream.of(n, n + 1).onClose(() -> inner.append('i'))),
                LongStream.of(99)).findFirst() + " " + inner);

        Source source = new Source(20, 23);
        System.out.println("external source " + StreamSupport.longStream(source, false)
                .map(n -> n - 1).sum() + " " + source.estimateSize());
        Spliterator<Long> generic = new Source(30, 32);
        generic.tryAdvance(append);
        generic.forEachRemaining(append);
        System.out.println("external bridge " + boxed);

        testDeferredSources();
    }

    private static void testRangeBoundaries() {
        Spliterator.OfLong empty = LongStream.range(1, 1).spliterator();
        System.out.println("empty range " + empty.estimateSize() + " " + empty.characteristics());
        System.out.println("closed high " + drain(LongStream.rangeClosed(Long.MAX_VALUE - 1,
                Long.MAX_VALUE).spliterator()));
        Spliterator.OfLong reversed = LongStream.range(1, Long.MIN_VALUE).spliterator();
        System.out.println("reversed range " + reversed.estimateSize() + " " + reversed.characteristics());
        System.out.println("largest sized " + LongStream.range(0, Long.MAX_VALUE)
                .spliterator().getExactSizeIfKnown());
        testOverflowRange("open", LongStream.range(Long.MIN_VALUE, Long.MAX_VALUE));
        testOverflowRange("closed", LongStream.rangeClosed(Long.MIN_VALUE, Long.MAX_VALUE));
        testOverflowRange("boundary", LongStream.rangeClosed(-1, Long.MAX_VALUE - 1));
    }

    private static void testOverflowRange(String label, LongStream stream) {
        Spliterator.OfLong values = stream.spliterator();
        System.out.println(label + " range size " + values.estimateSize() + " "
                + values.getExactSizeIfKnown() + " " + values.characteristics());
        Spliterator.OfLong prefix = values.trySplit();
        System.out.println(label + " range split " + prefix.estimateSize() + " " + values.estimateSize()
                + " " + first(prefix) + " " + first(values));
    }

    private static long first(Spliterator.OfLong values) {
        long[] first = {0};
        if (!values.tryAdvance((long value) -> first[0] = value)) {
            throw new IllegalStateException("empty split");
        }
        return first[0];
    }

    private static void testDeferredSources() {
        int[] calls = {0};
        LongStream source = StreamSupport.longStream(() -> {
            calls[0]++;
            return new Source(40, 43);
        }, SIZED_ORDERED, false);
        Spliterator.OfLong lazy = source.spliterator();
        System.out.println("deferred view " + calls[0]);
        System.out.println("deferred values " + lazy.estimateSize() + " " + drain(lazy)
                + " " + calls[0]);

        LongStream unused = StreamSupport.longStream(() -> {
            calls[0]++;
            return new Source(1, 3);
        }, SIZED_ORDERED, false);
        unused.close();
        System.out.println("deferred close " + calls[0]);

        Spliterator.OfLong wrapped = StreamSupport.longStream(() -> {
            calls[0]++;
            return new Source(1, 3, Spliterator.ORDERED);
        }, Spliterator.ORDERED, false).map(n -> n * 2).spliterator();
        System.out.println("deferred wrapped " + calls[0] + " "
                + wrapped.hasCharacteristics(Spliterator.ORDERED) + " " + calls[0]
                + " " + drain(wrapped));

        long cancelledCount = StreamSupport.longStream(() -> {
            calls[0]++;
            return new Source(1, 3, Spliterator.ORDERED);
        }, Spliterator.ORDERED, false).boxed().limit(0).count();
        System.out.println("deferred cancelled " + cancelledCount + " " + calls[0]);

        StringBuilder ordered = new StringBuilder();
        LongStream sized = StreamSupport.longStream(() -> {
            ordered.append('s');
            return new Source(1, 3);
        }, SIZED_ORDERED, false);
        long sizedCount = sized.peek(n -> ordered.append(n)).count();
        LongStream unsized = StreamSupport.longStream(() -> {
            ordered.append('u');
            return new Source(3, 6, Spliterator.ORDERED);
        }, Spliterator.ORDERED, false);
        long unsizedCount = unsized.peek(n -> ordered.append(n)).count();
        System.out.println("deferred count " + sizedCount + " " + unsizedCount + " " + ordered);
    }
}

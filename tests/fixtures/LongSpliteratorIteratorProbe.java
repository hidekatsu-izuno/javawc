import java.util.*;
import java.util.function.*;
import java.util.stream.LongStream;

public final class LongSpliteratorIteratorProbe {
    private static final class Source implements Spliterator.OfLong {
        private final long[] values;
        private int used;
        int advances;
        int bulkCalls;

        Source(long... values) { this.values = values; }

        public boolean tryAdvance(LongConsumer callback) {
            advances++;
            if (used == values.length) return false;
            callback.accept(values[used++]);
            return true;
        }

        public void forEachRemaining(LongConsumer callback) {
            bulkCalls++;
            while (used < values.length) callback.accept(values[used++]);
        }

        public OfLong trySplit() { throw new AssertionError("split"); }
        public long estimateSize() { throw new AssertionError("size"); }
        public int characteristics() { throw new AssertionError("characteristics"); }
    }

    static final class Both implements Consumer<Long>, LongConsumer {
        public void accept(long value) { System.out.println("primitive:" + value); }
        public void accept(Long value) { System.out.println("boxed:" + value); }
    }

    public static void main(String[] args) {
        Source source = new Source(Long.MIN_VALUE, -1, 7, Long.MAX_VALUE);
        PrimitiveIterator.OfLong iterator = Spliterators.iterator(source);
        System.out.println("factory:" + source.advances + ":" + source.bulkCalls + ":" +
            iterator.getClass().getName() + ":" + (iterator instanceof LongConsumer));
        System.out.println("prefetch:" + iterator.hasNext() + ":" + iterator.hasNext() + ":" +
            source.advances + ":" + iterator.nextLong() + ":" + ((Iterator<?>) iterator).next());
        System.out.println("pending:" + iterator.hasNext());
        try { iterator.forEachRemaining((LongConsumer) null); }
        catch (NullPointerException e) { System.out.println("null primitive callback:" + source.advances); }
        try { iterator.forEachRemaining((Consumer<Long>) null); }
        catch (NullPointerException e) { System.out.println("null boxed callback:" + source.advances); }
        iterator.forEachRemaining((Consumer<Long>) new Both());
        System.out.println("drained:" + source.bulkCalls + ":" + iterator.hasNext() + ":" + source.advances);
        try { iterator.nextLong(); }
        catch (NoSuchElementException e) { System.out.println("empty:" + source.advances); }

        Source boxed = new Source(10, 12, 14);
        PrimitiveIterator.OfLong asIterator = Spliterators.iterator(boxed);
        asIterator.forEachRemaining((Consumer<Long>) value -> System.out.println("boxing:" + value));
        System.out.println("boxed drain:" + boxed.bulkCalls + ":" + boxed.advances);
        PrimitiveIterator<Long, LongConsumer> erased = Spliterators.iterator(new Source(21, 22));
        erased.forEachRemaining((LongConsumer) value -> System.out.println("erased:" + value));

        PrimitiveIterator.OfLong streamSource = Spliterators.iterator(LongStream.of(30, 31).spliterator());
        System.out.println("stream:" + streamSource.nextLong() + ":" + streamSource.next());
        try { Spliterators.iterator((Spliterator.OfLong) null); }
        catch (NullPointerException e) { System.out.println("null source"); }
    }
}

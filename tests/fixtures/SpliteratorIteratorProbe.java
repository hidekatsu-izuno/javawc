import java.util.*;
import java.util.function.Consumer;

public final class SpliteratorIteratorProbe {
    private static final class Source implements Spliterator<String> {
        private final String[] data;
        private int index;
        int advances;
        int bulkCalls;
        boolean returnFalse;
        boolean throwAfterAccept;

        Source(String... data) {
            this.data = data;
        }

        public boolean tryAdvance(Consumer<? super String> action) {
            advances++;
            if (index == data.length) {
                return false;
            }
            action.accept(data[index++]);
            if (throwAfterAccept) {
                throwAfterAccept = false;
                throw new IllegalStateException("after accept");
            }
            return !returnFalse;
        }

        public void forEachRemaining(Consumer<? super String> action) {
            bulkCalls++;
            while (index < data.length) {
                action.accept(data[index++]);
            }
        }

        public Spliterator<String> trySplit() { throw new AssertionError("split"); }
        public long estimateSize() { throw new AssertionError("size"); }
        public int characteristics() { throw new AssertionError("characteristics"); }
    }

    public static void main(String[] args) {
        Source source = new Source(null, "a", "b", "c");
        Iterator<String> iterator = Spliterators.iterator(source);
        System.out.println("factory:" + source.advances + ":" + source.bulkCalls + ":" +
            iterator.getClass().getName() + ":" + (iterator instanceof Consumer));
        System.out.println("prefetch:" + iterator.hasNext() + ":" + iterator.hasNext() + ":" +
            source.advances + ":" + iterator.next() + ":" + iterator.next() + ":" + source.advances);
        try { iterator.remove(); }
        catch (UnsupportedOperationException error) { System.out.println("remove:" + error.getMessage()); }

        System.out.println("buffer:" + iterator.hasNext() + ":" + source.advances);
        try { iterator.forEachRemaining(null); }
        catch (NullPointerException error) { System.out.println("null callback:" + source.advances); }
        try {
            iterator.forEachRemaining(value -> { throw new IllegalArgumentException(value); });
        } catch (IllegalArgumentException error) {
            System.out.println("pending failed:" + error.getMessage() + ":" + source.bulkCalls);
        }
        iterator.forEachRemaining(value -> System.out.println("drain:" + value));
        System.out.println("drained:" + source.bulkCalls + ":" +
            iterator.hasNext() + ":" + iterator.hasNext() + ":" + source.advances);
        try { iterator.next(); }
        catch (NoSuchElementException error) { System.out.println("empty:" + source.advances); }

        Source odd = new Source("first", "second");
        odd.returnFalse = true;
        odd.throwAfterAccept = true;
        Iterator<String> oddIterator = Spliterators.iterator(odd);
        try { oddIterator.hasNext(); }
        catch (IllegalStateException error) { System.out.println(error.getMessage()); }
        System.out.println("only callback:" + oddIterator.hasNext() + ":" + oddIterator.next() + ":" +
            oddIterator.hasNext() + ":" + oddIterator.next() + ":" + odd.advances);

        Iterator<String> array = Spliterators.iterator(
            Spliterators.spliterator(new String[]{"x", null, "y"}, Spliterator.ORDERED));
        System.out.println("array pending:" + array.hasNext());
        array.forEachRemaining(value -> System.out.println("array:" + value));
        try { Spliterators.iterator((Spliterator<String>) null); }
        catch (NullPointerException error) { System.out.println("null source"); }
    }
}

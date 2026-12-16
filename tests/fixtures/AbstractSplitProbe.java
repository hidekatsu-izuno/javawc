import java.util.Spliterator;
import java.util.Spliterators;
import java.util.function.Consumer;
import java.util.stream.StreamSupport;

public class AbstractSplitProbe {
    static final class Source extends Spliterators.AbstractSpliterator<Integer> {
        private int cursor;
        private final int end;
        Source(int end, boolean known) {
            super(known ? end : Long.MAX_VALUE, ORDERED | (known ? SIZED : 0));
            this.end = end;
        }
        public boolean tryAdvance(Consumer<? super Integer> action) {
            if (cursor == end) return false;
            action.accept(cursor == 1 ? null : Integer.valueOf(cursor));
            cursor++;
            return true;
        }
    }

    static void check(int count, boolean known) {
        Source source = new Source(count, known);
        System.out.println(source.characteristics() + ":" + source.estimateSize());
        final int[] seen = {0};
        Consumer<Integer> verify = n -> {
            int index = seen[0]++;
            if (index == 1 ? n != null : n == null || n != index) throw new AssertionError(index);
        };
        Spliterator<Integer> batch;
        while ((batch = source.trySplit()) != null) {
            System.out.println(batch.estimateSize() + ":" + batch.characteristics()
                    + ":" + source.estimateSize());
            batch.forEachRemaining(verify);
        }
        source.forEachRemaining(verify);
        if (seen[0] != count) throw new AssertionError(seen[0]);
        System.out.println(seen[0]);
    }

    public static void main(String[] args) {
        check(0, true);
        check(1, true);
        check(3075, true);
        check(7, false);
        System.out.println(StreamSupport.stream(new Source(4, false), false).count());
    }
}

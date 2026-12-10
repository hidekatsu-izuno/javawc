import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Spliterator;
import java.util.concurrent.PriorityBlockingQueue;

public final class PriorityBlockingTraversalProbe {
    private static final class TrackingQueue extends PriorityBlockingQueue<Integer> {
        int copies;

        @Override
        public Integer[] toArray() {
            copies++;
            return super.toArray(new Integer[0]);
        }
    }

    private static final class Stop extends RuntimeException {}

    public static void main(String[] args) {
        TrackingQueue queue = new TrackingQueue();
        queue.add(3);
        queue.add(1);
        queue.add(2);
        Iterator<Integer> iterator = queue.iterator();
        Spliterator<Integer> split = queue.spliterator();
        System.out.println("construction " + queue.copies + " " + split.getClass().getName());
        System.out.println("characteristics " + split.characteristics() + " "
                + split.hasCharacteristics(Spliterator.NONNULL | Spliterator.SIZED | Spliterator.SUBSIZED)
                + " " + split.hasCharacteristics(Spliterator.ORDERED));
        try {
            split.getComparator();
            throw new AssertionError("unsorted spliterator has a comparator");
        } catch (IllegalStateException expected) {
            System.out.println("comparator " + queue.copies);
        }
        try {
            split.tryAdvance(null);
            throw new AssertionError("accepted null action");
        } catch (NullPointerException expected) {
            System.out.println("null action " + queue.copies);
        }

        queue.add(4);
        Spliterator<Integer> prefix = split.trySplit();
        System.out.println("binding " + queue.copies + " "
                + prefix.getExactSizeIfKnown() + " " + split.estimateSize());
        queue.add(5);
        List<Integer> elements = new ArrayList<Integer>();
        prefix.forEachRemaining(elements::add);
        split.forEachRemaining(elements::add);
        Collections.sort(elements);
        System.out.println("splits " + elements + " " + split.estimateSize() + " "
                + (prefix.trySplit() == null));

        elements.clear();
        iterator.forEachRemaining(elements::add);
        Collections.sort(elements);
        iterator.remove();
        System.out.println("iterator " + elements + " " + queue.size() + " " + queue.copies);

        Spliterator<Integer> throwing = queue.spliterator();
        try {
            throwing.tryAdvance(value -> { throw new Stop(); });
        } catch (Stop expected) {
            System.out.println("after tryAdvance " + throwing.estimateSize());
        }
        try {
            throwing.forEachRemaining(value -> { throw new Stop(); });
        } catch (Stop expected) {
            System.out.println("after remaining " + throwing.estimateSize());
        }

        Iterator<Integer> throwingIterator = queue.iterator();
        try {
            throwingIterator.forEachRemaining(value -> { throw new Stop(); });
        } catch (Stop expected) {
            String removal = "removed";
            try {
                throwingIterator.remove();
            } catch (IllegalStateException ignored) {
                removal = "illegal";
            }
            System.out.println("iterator exception " + throwingIterator.hasNext() + " "
                    + removal + " " + queue.size());
        }

        PriorityBlockingQueue<Integer> streamQueue = new PriorityBlockingQueue<Integer>();
        streamQueue.addAll(Arrays.asList(3, 1, 2));
        Object[] streamed = streamQueue.parallelStream().toArray();
        Arrays.sort(streamed);
        System.out.println("parallel " + Arrays.toString(streamed));
    }
}

import java.util.ArrayDeque;
import java.util.ConcurrentModificationException;
import java.util.Deque;
import java.util.Spliterator;
import java.util.stream.Stream;

public class ReversedDequeSpliteratorProbe {
    private static int sum;

    private static void info(Spliterator<Integer> cursor) {
        System.out.println(cursor.characteristics());
        System.out.println(cursor.getExactSizeIfKnown());
        System.out.println(cursor.hasCharacteristics(Spliterator.ORDERED));
        System.out.println(cursor.hasCharacteristics(Spliterator.NONNULL));
    }

    public static void main(String[] args) {
        Deque<Integer> base = new ArrayDeque<>(5);
        Deque<Integer> reverse = base.reversed();
        Spliterator<Integer> empty = reverse.spliterator();
        info(empty);
        System.out.println(empty.trySplit() == null);
        System.out.println(empty.tryAdvance(n -> System.out.println(n)));
        for (int i = 0; i < 4; ++i) base.addLast(i);
        base.removeFirst();
        base.removeFirst();
        base.addLast(4);
        base.addLast(5);
        Spliterator<Integer> cursor = reverse.spliterator();
        System.out.println(cursor.characteristics());
        base.addLast(6);
        info(cursor);
        cursor.tryAdvance(n -> System.out.println(n));
        System.out.println(cursor.estimateSize());
        Spliterator<Integer> batch = cursor.trySplit();
        info(batch);
        System.out.println(cursor.estimateSize());
        base.clear();
        batch.forEachRemaining(n -> System.out.println(n));
        System.out.println(cursor.trySplit() == null);
        try { cursor.tryAdvance(null); }
        catch (NullPointerException expected) { System.out.println("null consumer"); }

        base.add(9);
        Spliterator<Integer> bound = reverse.spliterator();
        System.out.println(bound.estimateSize());
        base.removeLast();
        try { bound.tryAdvance(n -> System.out.println(n)); }
        catch (ConcurrentModificationException expected) { System.out.println("changed"); }
        base.addLast(7);
        Stream<Integer> stream = reverse.stream();
        base.addFirst(8);
        stream.forEachOrdered(n -> System.out.println(n));
        System.out.println(reverse.parallelStream().isParallel());
        info(reverse.parallelStream().spliterator());
        info(reverse.reversed().spliterator());

        base.clear();
        for (int i = 0; i < 1050; ++i) base.addLast(i);
        Spliterator<Integer> tail = reverse.spliterator();
        Spliterator<Integer> head = tail.trySplit();
        System.out.println(head.estimateSize());
        System.out.println(tail.estimateSize());
        head.forEachRemaining(n -> sum += n);
        System.out.println(sum);
        tail.forEachRemaining(n -> sum += n);
        System.out.println(sum);
    }
}

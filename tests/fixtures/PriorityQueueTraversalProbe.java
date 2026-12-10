import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Comparator;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.PriorityQueue;
import java.util.Spliterator;

public final class PriorityQueueTraversalProbe {
    private static PriorityQueue<Integer> queue(Integer... values) {
        return new PriorityQueue<>(Arrays.asList(values));
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    private static void split() {
        PriorityQueue<Integer> values = queue(5, 3, 7, 1, 2, 6);
        Collection<Integer> source = values;
        Spliterator<Integer> tail = source.spliterator();
        System.out.println("class " + tail.getClass().getName());
        System.out.println("flags " + tail.characteristics() + " "
                + tail.hasCharacteristics(Spliterator.SIZED | Spliterator.SUBSIZED | Spliterator.NONNULL)
                + " " + tail.hasCharacteristics(Spliterator.ORDERED | Spliterator.SORTED));
        outcome("comparator", () -> tail.getComparator());
        outcome("null callback", () -> tail.tryAdvance(null));
        values.add(4);
        System.out.println("late " + tail.getExactSizeIfKnown());
        ArrayList<Integer> visits = new ArrayList<>();
        Spliterator<Integer> head = tail.trySplit();
        Spliterator<Integer> first = head.trySplit();
        System.out.println("estimates " + first.estimateSize() + " " + head.estimateSize() + " " + tail.estimateSize());
        System.out.println("first " + first.tryAdvance(visits::add) + " " + first.tryAdvance(visits::add)
                + " " + first.estimateSize() + " " + first.trySplit());
        head.forEachRemaining(visits::add);
        tail.forEachRemaining(visits::add);
        System.out.println("traversal " + visits + " " + Arrays.toString(values.toArray()));
        System.out.println("stream " + source.stream().count() + " " + source.stream().findFirst().get());

        Spliterator<Integer> failed = source.spliterator();
        outcome("bulk callback", () -> failed.forEachRemaining(value -> { throw new IllegalStateException(); }));
        System.out.println("bulk exhausted " + failed.estimateSize());
        Spliterator<Integer> stale = source.spliterator();
        stale.estimateSize();
        values.clear();
        outcome("stale advance", () -> stale.tryAdvance(visits::add));
        outcome("stale each", () -> stale.forEachRemaining(visits::add));
    }

    private static void releaseSensitive() {
        PriorityQueue<Integer> values = queue(1, 2, 3, 4);
        Spliterator<Integer> mutated = values.spliterator();
        StringBuilder visits = new StringBuilder();
        outcome("advance mutation", () -> mutated.tryAdvance(value -> {
            visits.append(value.intValue());
            values.add(5);
        }));
        outcome("advance after mutation", () -> mutated.tryAdvance(value -> visits.append(value.intValue())));
        System.out.println("advance callbacks " + visits);
        Spliterator<Integer> consumed = values.spliterator();
        consumed.forEachRemaining(value -> {});
        values.add(6);
        System.out.println("after bulk growth " + consumed.getExactSizeIfKnown() + " "
                + consumed.tryAdvance(value -> visits.append(value.intValue())) + " " + visits);

        PriorityQueue<Integer> filtered = queue(1, 2, 3, 4, 5, 6);
        Iterator<Integer> beforeNoop = filtered.iterator();
        System.out.println("no removal " + filtered.removeIf(value -> false));
        outcome("iterator after no removal", () -> beforeNoop.next());
        ArrayList<Integer> predicateVisits = new ArrayList<>();
        outcome("predicate throws", () -> filtered.removeIf(value -> {
            predicateVisits.add(value);
            if (value == 3) throw new IllegalStateException();
            return value < 3;
        }));
        System.out.println("after exception " + predicateVisits + " " + filtered);

        PriorityQueue<Integer> changed = queue(1, 2, 3, 4);
        ArrayList<Integer> mutatingVisits = new ArrayList<>();
        outcome("predicate mutates", () -> changed.removeIf(value -> {
            mutatingVisits.add(value);
            if (value == 1) changed.add(5);
            return false;
        }));
        System.out.println("after mutation " + mutatingVisits + " " + changed);

        PriorityQueue<Integer> traversed = queue(1, 2, 3, 4);
        ArrayList<Integer> eachVisits = new ArrayList<>();
        outcome("each mutates", () -> traversed.forEach(value -> {
            eachVisits.add(value);
            if (value == 1) traversed.add(5);
        }));
        System.out.println("each callbacks " + eachVisits);
    }

    private static void bulk() {
        Comparator<Integer> descending = (left, right) -> Integer.compare(right, left);
        PriorityQueue<Integer> values = new PriorityQueue<>(1, descending);
        for (int index = 0; index < 140; index++) values.add(index);
        Collection<Integer> source = values;
        outcome("null predicate", () -> source.removeIf(null));
        outcome("null membership", () -> source.retainAll(null));
        System.out.println("predicate " + source.removeIf(value -> value % 3 == 1) + " " + source.size());
        System.out.println("retain " + source.retainAll(Arrays.asList(0, 2, 5, 6, 65, 66, 137, 138)) + " " + source.size());
        System.out.println("membership " + source.removeAll(Arrays.asList(6, 65)) + " " + source.size());
        System.out.println("no removals " + source.removeAll(Arrays.asList(-4, -2)));
        while (!values.isEmpty()) System.out.println("poll " + values.remove());
        values.addAll(Arrays.asList(3, 2, 1));
        System.out.println("remove self " + source.removeAll(source) + " " + source.size());
        values.add(5);
        System.out.println("reuse " + values.remove());
    }

    public static void main(String[] args) {
        split();
        bulk();
        if (args.length == 0) releaseSensitive();
    }
}

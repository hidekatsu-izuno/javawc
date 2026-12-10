import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.Spliterator;

public final class LinkedListSpliteratorProbe {
    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    private static void binding() {
        LinkedList<Integer> values = new LinkedList<>(Arrays.asList(4, null, 6));
        Deque<Integer> queue = values;
        Spliterator<Integer> cursor = queue.spliterator();
        System.out.println("class " + cursor.getClass().getName() + " flags " + cursor.characteristics());
        outcome("comparator", () -> cursor.getComparator());
        outcome("null advance", () -> cursor.tryAdvance(null));
        outcome("null bulk", () -> cursor.forEachRemaining(null));
        values.addFirst(3);
        System.out.println("late " + cursor.estimateSize() + " " + cursor.getExactSizeIfKnown());
        values.set(0, 1);
        ArrayList<Integer> visits = new ArrayList<>();
        System.out.println("advance " + cursor.tryAdvance(visits::add) + " " + cursor.estimateSize());
        Spliterator<Integer> snapshot = cursor.trySplit();
        System.out.println("snapshot " + snapshot.getClass().getName() + " " + snapshot.estimateSize()
                + " " + cursor.estimateSize());
        values.set(1, 8);
        values.add(9);
        snapshot.forEachRemaining(visits::add);
        System.out.println("values " + visits + " " + snapshot.estimateSize() + " " + cursor.tryAdvance(visits::add));
        outcome("empty stale bulk", () -> cursor.forEachRemaining(visits::add));
        System.out.println("stream " + values.stream().count() + " " + values.stream().findFirst().get());
    }

    private static String consume(Spliterator<Integer> source) {
        int[] result = {0, -1, -1};
        source.forEachRemaining(value -> {
            if (result[0] == 0) result[1] = value;
            result[0]++;
            result[2] = value;
        });
        return result[0] + " " + result[1] + " " + result[2];
    }

    private static void batches() {
        LinkedList<Integer> values = new LinkedList<>();
        for (int index = 0; index < 4101; index++) values.add(index);
        Spliterator<Integer> tail = values.spliterator();
        Spliterator<Integer> first = tail.trySplit();
        Spliterator<Integer> second = tail.trySplit();
        Spliterator<Integer> half = first.trySplit();
        System.out.println("split sizes " + half.estimateSize() + " " + first.estimateSize() + " "
                + second.estimateSize() + " " + tail.estimateSize());
        System.out.println("split visits " + consume(half) + " / " + consume(first)
                + " / " + consume(second) + " / " + consume(tail));
        System.out.println("exhausted " + tail.trySplit() + " " + tail.tryAdvance(value -> {}));
    }

    private static void mutations() {
        LinkedList<Integer> values = new LinkedList<>(Arrays.asList(1, 2, 3));
        Spliterator<Integer> advanced = values.spliterator();
        ArrayList<Integer> visits = new ArrayList<>();
        outcome("advance mutation", () -> advanced.tryAdvance(value -> {
            visits.add(value);
            values.add(4);
        }));
        System.out.println("continued " + advanced.estimateSize() + " " + visits);

        Spliterator<Integer> each = values.spliterator();
        outcome("bulk mutation", () -> each.forEachRemaining(value -> {
            visits.add(value);
            if (value != null && value == 1) {
                System.out.println("reentrant " + each.estimateSize() + " " + each.tryAdvance(visits::add));
                values.clear();
            }
        }));
        System.out.println("bulk values " + visits + " " + each.estimateSize());

        values.addAll(Arrays.asList(6, 7, 8));
        Spliterator<Integer> stale = values.spliterator();
        stale.estimateSize();
        values.removeFirst();
        Spliterator<Integer> snapshot = stale.trySplit();
        System.out.println("split after remove " + snapshot.estimateSize() + " " + stale.estimateSize());
        snapshot.forEachRemaining(visits::add);
        outcome("after detached node", () -> stale.forEachRemaining(visits::add));
        System.out.println("detached values " + visits);

        Spliterator<Integer> failed = values.spliterator();
        outcome("callback failure", () -> failed.forEachRemaining(value -> { throw new IllegalStateException(); }));
        System.out.println("exhausted after failure " + failed.getExactSizeIfKnown());
    }

    private static void directNodes() {
        List<Integer> values = new LinkedList<Integer>() {
            public int size() { throw new IllegalStateException("size override"); }
            public Iterator<Integer> iterator() { throw new IllegalStateException("iterator override"); }
        };
        values.add(5);
        values.add(8);
        Spliterator<Integer> cursor = values.spliterator();
        System.out.println("direct nodes " + cursor.estimateSize() + " " + consume(cursor));
    }

    public static void main(String[] args) {
        binding();
        batches();
        mutations();
        directNodes();
    }
}

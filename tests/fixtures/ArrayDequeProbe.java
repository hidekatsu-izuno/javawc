import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.Collection;
import java.util.Deque;
import java.util.Iterator;
import java.util.Spliterator;
import java.util.function.Consumer;

public final class ArrayDequeProbe {
    private static final class TracedDeque extends ArrayDeque<String> {
        int additions;

        @Override public void addFirst(String value) {
            additions++;
            super.addFirst(value);
        }

        @Override public void addLast(String value) {
            additions++;
            super.addLast(value);
        }

        @Override public String pollFirst() {
            String result = super.pollFirst();
            return result == null ? null : result + "!";
        }
    }

    private static final class CustomTraversal extends ArrayDeque<String> {
        @Override public void forEach(Consumer<? super String> action) {
            action.accept("callback");
        }
    }

    private static void expect(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " returned");
        } catch (RuntimeException exception) {
            System.out.println(label + " " + exception.getClass().getName());
        }
    }

    public static void main(String[] args) {
        Deque<String> deque = new ArrayDeque<>(3);
        System.out.println("empty " + deque.pollFirst() + " " + deque.peekLast() + " " + deque.isEmpty());
        expect("remove-empty", () -> deque.removeFirst());
        expect("get-empty", () -> deque.getLast());
        expect("push-null", () -> deque.push(null));
        System.out.println("search-null " + deque.contains(null) + " " + deque.remove(null));

        for (int i = 0; i < 96; i++) {
            deque.addLast("e" + i);
            if ((i % 2) == 0) deque.removeFirst();
        }
        for (int i = 0; i < 12; i++) {
            deque.removeLast();
            deque.addFirst("f" + i);
        }
        deque.addFirst("duplicate");
        deque.addLast("duplicate");
        deque.addFirst("duplicate");
        System.out.println("occurrence " + deque.removeLastOccurrence("duplicate") + " "
            + deque.removeFirstOccurrence("duplicate") + " " + deque.remove("e58")
            + " " + deque.remove("f2") + " " + deque.remove("e80"));
        System.out.println("wrap " + deque);

        Iterator<String> iterator = deque.iterator();
        expect("remove-before-next", () -> iterator.remove());
        for (int i = 0; iterator.hasNext(); i++) {
            iterator.next();
            if ((i % 3) == 0) iterator.remove();
        }
        Iterator<String> backwards = deque.descendingIterator();
        for (int i = 0; backwards.hasNext(); i++) {
            backwards.next();
            if ((i % 4) == 0) backwards.remove();
        }
        System.out.println("iterator-delete " + deque);
        StringBuilder iteration = new StringBuilder();
        Iterator<String> descending = deque.descendingIterator();
        descending.next();
        descending.forEachRemaining(value -> iteration.append(value).append(','));
        System.out.println("descending " + iteration);
        expect("past-end", () -> descending.next());

        boolean removed = deque.removeIf(value -> value.startsWith("e"));
        boolean retained = deque.retainAll(Arrays.asList("f10", "f8", "f4", "f1"));
        boolean removedAll = deque.removeAll(Arrays.asList("f4", "missing"));
        System.out.println("bulk " + removed + " " + retained + " " + removedAll + " " + deque);
        Collection<String> append = Arrays.asList("a", "b", "c");
        deque.addAll(append);
        StringBuilder order = new StringBuilder();
        deque.forEach(value -> order.append(value).append(','));
        System.out.println("foreach " + order);
        CustomTraversal custom = new CustomTraversal();
        custom.addLast("iterator");
        ArrayDeque<String> copied = new ArrayDeque<>(custom);
        copied.addAll(custom);
        System.out.println("custom-source " + copied);

        ArrayDeque<String> failing = new ArrayDeque<>(append);
        expect("predicate", () -> failing.removeIf(value -> {
            if (value.equals("b")) throw new IllegalArgumentException("callback");
            return true;
        }));
        System.out.println("after-predicate " + failing);
        expect("append-null", () -> failing.addAll(Arrays.asList("x", null, "y")));
        System.out.println("after-append " + failing);

        String[] oversized = new String[deque.size() + 2];
        oversized[deque.size()] = "replace";
        oversized[deque.size() + 1] = "retain";
        System.out.println("arrays " + (deque.toArray(oversized) == oversized) + " "
            + oversized[deque.size()] + " " + oversized[deque.size() + 1] + " "
            + deque.toArray(new String[0]).length + " " + deque.toArray().length);
        expect("null-array", () -> deque.toArray((String[]) null));
        ArrayDeque<Object> mixed = new ArrayDeque<>();
        mixed.add("first");
        mixed.add(Integer.valueOf(1));
        String[] incompatible = {"old", "old", "old"};
        expect("array-store", () -> mixed.toArray(incompatible));
        System.out.println("after-store " + incompatible[0] + " " + incompatible[1]);

        TracedDeque traced = new TracedDeque();
        traced.offer("one");
        traced.push("two");
        TracedDeque clone = (TracedDeque) traced.clone();
        traced.clear();
        System.out.println("clone " + clone.additions + " " + traced + " "
            + clone.removeFirst() + " " + clone);

        ArrayDeque<String> splitSource = new ArrayDeque<>(append);
        Spliterator<String> rest = splitSource.spliterator();
        splitSource.addLast("late");
        long estimated = rest.getExactSizeIfKnown();
        Spliterator<String> prefix = rest.trySplit();
        StringBuilder splitItems = new StringBuilder();
        prefix.forEachRemaining(value -> splitItems.append(value).append(','));
        boolean advanced = rest.tryAdvance(value -> splitItems.append(value).append(','));
        rest.forEachRemaining(value -> splitItems.append(value).append(','));
        System.out.println("split " + estimated + " " + prefix.estimateSize() + " " + rest.estimateSize()
            + " " + rest.hasCharacteristics(Spliterator.ORDERED | Spliterator.NONNULL)
            + " " + advanced + " " + splitItems);
        expect("split-comparator", () -> rest.getComparator());
    }
}

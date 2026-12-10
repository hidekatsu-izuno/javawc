import java.util.AbstractSet;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.NavigableSet;
import java.util.PriorityQueue;
import java.util.SortedSet;
import java.util.Spliterator;

public final class SortedSetProbe {
    static final class Numbers extends AbstractSet<Integer> implements NavigableSet<Integer> {
        private final List<Integer> elements;
        private final boolean descending;
        private final Comparator<Integer> reverse;
        int comparisons;

        Numbers() { this(new ArrayList<>(Arrays.asList(1, 3, 5, 7)), false, null); }

        private Numbers(List<Integer> elements, boolean descending, Comparator<Integer> reverse) {
            this.elements = elements;
            this.descending = descending;
            this.reverse = reverse == null ? (left, right) -> {
                comparisons++;
                return Integer.compare(right, left);
            } : reverse;
        }

        public int size() { return elements.size(); }
        private int index(int offset) { return descending ? size() - 1 - offset : offset; }
        private int compare(int first, int second) {
            return descending ? reverse.compare(first, second) : Integer.compare(first, second);
        }
        public Comparator<? super Integer> comparator() { return descending ? reverse : null; }
        public Integer first() { return elements.get(index(0)); }
        public Integer last() { return elements.get(index(size() - 1)); }
        public Iterator<Integer> iterator() {
            if (!descending) return elements.iterator();
            return new Iterator<Integer>() {
                final ListIterator<Integer> cursor = elements.listIterator(elements.size());
                public boolean hasNext() { return cursor.hasPrevious(); }
                public Integer next() { return cursor.previous(); }
                public void remove() { cursor.remove(); }
            };
        }
        public boolean add(Integer value) {
            int at = 0;
            while (at < size() && elements.get(at) < value) at++;
            if (at < size() && elements.get(at).equals(value)) return false;
            elements.add(at, value);
            return true;
        }
        private int bound(int value, boolean inclusive) {
            for (int offset = 0; offset < size(); offset++) {
                int order = compare(elements.get(index(offset)), value);
                if (order > 0 || (order == 0 && inclusive)) return offset;
            }
            return size();
        }
        private Integer at(int offset) {
            return offset < 0 || offset >= size() ? null : elements.get(index(offset));
        }
        public Integer lower(Integer value) { return at(bound(value, true) - 1); }
        public Integer floor(Integer value) { return at(bound(value, false) - 1); }
        public Integer ceiling(Integer value) { return at(bound(value, true)); }
        public Integer higher(Integer value) { return at(bound(value, false)); }
        public Integer pollFirst() { return isEmpty() ? null : elements.remove(index(0)); }
        public Integer pollLast() { return isEmpty() ? null : elements.remove(index(size() - 1)); }
        public Iterator<Integer> descendingIterator() { return descendingSet().iterator(); }
        public NavigableSet<Integer> descendingSet() { return new Numbers(elements, !descending, reverse); }
        private NavigableSet<Integer> range(int from, int to) {
            int start = descending ? size() - to : from;
            int end = descending ? size() - from : to;
            return new Numbers(elements.subList(start, end), descending, reverse);
        }
        public NavigableSet<Integer> headSet(Integer to, boolean inclusive) {
            return range(0, bound(to, !inclusive));
        }
        public NavigableSet<Integer> tailSet(Integer from, boolean inclusive) {
            return range(bound(from, inclusive), size());
        }
        public NavigableSet<Integer> subSet(Integer from, boolean fromInclusive, Integer to, boolean toInclusive) {
            if (compare(from, to) > 0) throw new IllegalArgumentException();
            int start = bound(from, fromInclusive);
            return range(start, Math.max(start, bound(to, !toInclusive)));
        }
        public SortedSet<Integer> headSet(Integer to) { return headSet(to, false); }
        public SortedSet<Integer> tailSet(Integer from) { return tailSet(from, true); }
        public SortedSet<Integer> subSet(Integer from, Integer to) { return subSet(from, true, to, false); }
    }

    static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException expected) {
            System.out.println(label + " " + expected.getClass().getSimpleName());
        }
    }

    private static String drain(PriorityQueue<Integer> queue) {
        List<Integer> values = new ArrayList<>();
        for (Integer value; (value = queue.poll()) != null;) values.add(value);
        return values.toString();
    }

    public static void main(String[] args) {
        Numbers base = new Numbers();
        NavigableSet<Integer> reversed = base.descendingSet();
        SortedSet<Integer> view = Collections.unmodifiableSortedSet(reversed);
        System.out.println("sorted " + view.getClass().getName() + " " + view.first() + " " + view.last()
                + " " + (view.comparator() == reversed.comparator()));
        System.out.println("exact wrapper " + (Collections.unmodifiableSortedSet(view) == view));
        System.out.println("ranges " + view.headSet(3) + " " + view.tailSet(5) + " " + view.subSet(7, 3));
        outcome("range write", () -> view.subSet(7, 3).clear());
        outcome("iterator write", () -> {
            Iterator<Integer> it = view.iterator();
            it.next();
            it.remove();
        });
        outcome("null view", () -> Collections.unmodifiableSortedSet(null));
        view.iterator().forEachRemaining(value -> System.out.println("ordered " + value.intValue()));

        Spliterator<Integer> split = view.spliterator();
        System.out.println("spliterator " + split.getClass().getName() + " " + split.characteristics()
                + " " + (split.getComparator() == reversed.comparator()));
        base.add(4);
        System.out.println("late size " + split.estimateSize());
        List<Integer> copied = new ArrayList<>();
        split.trySplit().forEachRemaining(copied::add);
        System.out.println("split " + copied + " " + view);

        int before = base.comparisons;
        PriorityQueue<Integer> fromSorted = new PriorityQueue<>(view);
        PriorityQueue<Integer> fromCollection = new PriorityQueue<>((Collection<Integer>) view);
        System.out.println("heap construction " + (base.comparisons - before) + " "
                + (fromSorted.comparator() == view.comparator()) + " "
                + (fromCollection.comparator() == view.comparator()) + " " + Arrays.toString(fromSorted.toArray()));
        base.add(6);
        System.out.println("independent " + view + " " + drain(fromSorted) + " " + drain(fromCollection));
        System.out.println("natural " + drain(new PriorityQueue<>(base)));
        SortedSet<Integer> empty = view.headSet(view.first());
        PriorityQueue<Integer> emptyCopy = new PriorityQueue<>(empty);
        System.out.println("empty source " + (emptyCopy.comparator() == view.comparator()) + " "
                + emptyCopy.peek() + " " + emptyCopy.offer(9) + " " + emptyCopy.poll());
        outcome("null source", () -> new PriorityQueue<Integer>((SortedSet<Integer>) null));
        SortedSet<Integer> nullable = new Numbers(new ArrayList<>(Arrays.asList(1, null)),
                true, (left, right) -> left == null ? (right == null ? 0 : -1)
                        : (right == null ? 1 : Integer.compare(right, left)));
        outcome("null element", () -> new PriorityQueue<>(nullable));

        NavigableSet<Integer> nav = Collections.unmodifiableNavigableSet(base);
        System.out.println("navigable " + nav.getClass().getName() + " "
                + (Collections.unmodifiableNavigableSet(nav) == nav) + " "
                + nav.lower(5) + " " + nav.floor(5) + " " + nav.ceiling(5) + " " + nav.higher(5));
        System.out.println("inclusive " + nav.subSet(3, false, 6, true)
                + " " + nav.headSet(3, true) + " " + nav.tailSet(6, false) + " " + nav.descendingSet());
        System.out.println("descending " + nav.descendingIterator().next());
        outcome("poll", () -> nav.pollLast());
        outcome("descending mutation", () -> nav.descendingSet().clear());
        System.out.println("still present " + nav);
    }
}

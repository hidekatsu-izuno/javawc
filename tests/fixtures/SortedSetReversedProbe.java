import java.util.AbstractSet;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.NavigableSet;
import java.util.SequencedCollection;
import java.util.SequencedSet;
import java.util.SortedSet;
import java.util.Spliterator;
import java.util.TreeSet;

public final class SortedSetReversedProbe {
    private static final class SortedOnly<T> extends AbstractSet<T> implements SortedSet<T> {
        private final SortedSet<T> data;

        SortedOnly(SortedSet<T> data) {
            this.data = data;
        }

        public Comparator<? super T> comparator() { return data.comparator(); }
        public T first() { return data.first(); }
        public T last() { return data.last(); }
        public int size() { return data.size(); }
        public Iterator<T> iterator() { return data.iterator(); }
        public boolean add(T value) { return data.add(value); }
        public boolean remove(Object value) { return data.remove(value); }
        public SortedSet<T> headSet(T value) { return new SortedOnly<>(data.headSet(value)); }
        public SortedSet<T> tailSet(T value) { return new SortedOnly<>(data.tailSet(value)); }
        public SortedSet<T> subSet(T from, T to) { return new SortedOnly<>(data.subSet(from, to)); }
    }

    public static void main(String[] args) {
        SortedSet<Integer> base = new SortedOnly<>(new TreeSet<>(List.of(1, 3, 5, 7, 9)));
        SortedSet<Integer> reversed = base.reversed();
        SequencedSet<Integer> sequenced = base;
        SequencedCollection<Integer> sequence = base;
        System.out.println(reversed.getClass().getName() + " " + (reversed.reversed() == base)
                + " " + sequenced.reversed() + " " + sequence.reversed());
        System.out.println("order " + reversed + " " + reversed.first() + " " + reversed.last()
                + " " + reversed.getFirst() + " " + reversed.getLast()
                + " " + reversed.comparator().compare(3, 7));
        System.out.println("add " + reversed.add(7) + " " + reversed.add(8) + " " + base);
        Iterator<Integer> it = reversed.iterator();
        outcome("remove before next", it::remove);
        System.out.println("cursor " + it.next());
        it.remove();
        outcome("remove twice", it::remove);
        base.add(6);
        System.out.println("cursor " + it.next() + ":" + it.next() + ":" + it.next() + " " + reversed);
        System.out.println("equals " + reversed.equals(base) + " " + base.equals(reversed)
                + " " + (reversed.hashCode() == base.hashCode()) + " " + reversed.equals(List.of(3)));
        System.out.println("plain " + Arrays.toString(reversed.toArray()));
        Integer[] target = new Integer[9];
        target[8] = 99;
        System.out.println("typed " + (reversed.toArray(target) == target) + " " + Arrays.toString(target));
        System.out.println("generated " + Arrays.toString(reversed.toArray(Integer[]::new)));
        outcome("wrong array type", () -> reversed.toArray(new String[0]));
        List<Integer> each = new ArrayList<>();
        reversed.forEach(each::add);
        Spliterator<Integer> split = reversed.spliterator();
        System.out.println("traversal " + each + " " + reversed.stream().toList() + " " + split.characteristics());
        outcome("unsorted spliterator comparator", split::getComparator);
        outcome("positioned add", () -> reversed.addLast(9));

        SortedSet<Integer> head = reversed.headSet(5);
        SortedSet<Integer> tail = reversed.tailSet(5);
        SortedSet<Integer> range = reversed.subSet(7, 3);
        System.out.println("ranges " + head + " " + tail + " " + range + " " + range.size()
                + " " + range.getFirst() + " " + range.getLast() + " " + range.reversed());
        System.out.println("range order " + (range.comparator() == reversed.comparator())
                + " " + range.headSet(5) + " " + range.tailSet(6) + " " + range.subSet(7, 5));
        outcome("outside nested endpoint", () -> range.headSet(3));
        outcome("outside write", () -> range.add(9));
        System.out.println("range writes " + range.add(4) + " " + range.remove(5)
                + " " + range.remove(8) + " " + range + " " + base);
        Iterator<Integer> ranged = range.iterator();
        ranged.next();
        outcome("range iterator remove", ranged::remove);
        System.out.println("bulk " + reversed.removeAll(List.of(4, 8)) + " "
                + reversed.addAll(List.of(2, 8)) + " " + reversed.retainAll(List.of(1, 2, 3, 6, 7, 8))
                + " " + reversed.removeFirst() + " " + reversed.removeLast() + " " + base);
        System.out.println("empty range " + reversed.subSet(6, 6));
        outcome("empty range end", reversed.headSet(30)::first);

        SortedSet<Integer> unmodifiable = Collections.unmodifiableSortedSet(base);
        SortedSet<Integer> unmodifiableReverse = unmodifiable.reversed();
        System.out.println("readonly " + unmodifiableReverse + " " + (unmodifiableReverse.reversed() == unmodifiable));
        outcome("readonly add", () -> unmodifiableReverse.add(9));
        outcome("readonly iterator remove", () -> {
            Iterator<Integer> cursor = unmodifiableReverse.iterator();
            cursor.next();
            cursor.remove();
        });

        Comparator<Integer> reverseOrder = Comparator.reverseOrder();
        SortedSet<Integer> custom = new SortedOnly<>(new TreeSet<>(reverseOrder));
        custom.addAll(List.of(2, 6, 4));
        System.out.println("custom " + custom.reversed() + " " + custom.reversed().comparator().compare(2, 6));
        Comparator<Integer> nullFirst = (left, right) -> left == null ? (right == null ? 0 : -1)
                : (right == null ? 1 : Integer.compare(left, right));
        SortedSet<Integer> nullable = new SortedOnly<>(new TreeSet<>(nullFirst));
        nullable.add(2);
        nullable.add(null);
        Iterator<Integer> nullableCursor = nullable.reversed().iterator();
        System.out.println("nullable " + Arrays.toString(nullable.reversed().toArray()) + " "
                + nullableCursor.next() + " " + nullableCursor.next() + " " + nullableCursor.hasNext());
        outcome("remove null from cursor", nullableCursor::remove);
        NavigableSet<Integer> navigable = new TreeSet<>(base);
        SortedSet<Integer> sortedNavigable = navigable;
        System.out.println("navigable " + sortedNavigable.reversed() + " "
                + (sortedNavigable.reversed() instanceof NavigableSet));
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }
}

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.NavigableSet;
import java.util.SortedSet;
import java.util.TreeSet;

public final class TreeSetRangeProbe {
    private static void outcome(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName() + " " + failure.getMessage());
        }
    }

    private static void boundaries() {
        TreeSet<Integer> root = new TreeSet<>(Arrays.asList(0, 1, 2, 3, 5, 7, 8, 9, 10));
        NavigableSet<Integer> view = root.subSet(2, false, 8, false);
        NavigableSet<Integer> descending = view.descendingSet();
        System.out.println("initial " + view + " " + descending + " " + view.size() + " " + view.first() + " " + view.last());
        System.out.println("legacy " + root.headSet(2) + " " + root.tailSet(8)
                + " " + root.subSet(1, 3) + " " + descending.subSet(7, 3));
        System.out.println("open endpoints " + view.tailSet(2, false) + " " + view.headSet(8, false)
                + " " + descending.headSet(2, false) + " " + descending.tailSet(8, false));
        outcome("closed lower", () -> view.tailSet(2, true));
        outcome("closed upper", () -> view.headSet(8, true));
        outcome("from outside", () -> view.subSet(1, false, 7, true));
        outcome("to outside", () -> descending.subSet(7, true, 0, false));
        outcome("inverted", () -> descending.subSet(3, true, 7, true));
        outcome("null natural endpoint", () -> root.headSet(null, true));
        System.out.println("single and empty " + root.subSet(5, true, 5, true)
                + " " + root.subSet(5, true, 5, false).isEmpty());

        System.out.println("contains " + view.contains(2) + " " + view.contains(3) + " " + view.remove(8));
        outcome("add outside", () -> view.add(8));
        outcome("prefix insert", () -> view.addAll(Arrays.asList(4, 6, 10)));
        System.out.println("after insert " + view + " " + descending + " " + view.size());
        root.remove(5);
        root.add(11);
        System.out.println("after root edit " + view + " " + descending.size() + " " + view.size());
        System.out.println("clamp up " + view.lower(100) + " " + view.floor(8) + " " + view.ceiling(2)
                + " " + view.higher(-100));
        System.out.println("clamp down " + descending.lower(-100) + " " + descending.floor(1) + " "
                + descending.ceiling(8) + " " + descending.higher(100));

        @SuppressWarnings("unchecked")
        TreeSet<Integer> copied = (TreeSet<Integer>) ((TreeSet<Integer>) descending).clone();
        copied.add(25);
        System.out.println("clone " + copied + " " + descending + " " + copied.first());
        SortedSet<Integer> wrapped = Collections.unmodifiableNavigableSet(view).subSet(3, 7);
        System.out.println("wrap " + wrapped + " " + wrapped.comparator());
        outcome("read only", wrapped::clear);
    }

    private static void cursors() {
        TreeSet<Integer> root = new TreeSet<>();
        for (int index = 0; index <= 18; index++) root.add(index);
        NavigableSet<Integer> view = root.subSet(4, true, 14, true);
        List<Integer> seen = new ArrayList<>();
        Iterator<Integer> forward = view.iterator();
        while (forward.hasNext()) {
            int value = forward.next();
            seen.add(value);
            if (value % 3 == 0) forward.remove();
        }
        System.out.println("iterator and remove " + seen + " " + view + " " + root.size());
        outcome("beyond upper", forward::next);
        Iterator<Integer> reverse = view.descendingIterator();
        seen.clear();
        while (reverse.hasNext()) {
            int value = reverse.next();
            seen.add(value);
            if ((value & 1) == 0) reverse.remove();
        }
        System.out.println("reverse and remove " + seen + " " + view);
        outcome("beyond lower", reverse::next);

        Iterator<Integer> stale = view.iterator();
        root.add(200);
        outcome("outside invalidates", stale::next);
        System.out.println("poll both " + view.pollFirst() + " " + view.descendingSet().pollFirst());
        view.descendingSet().clear();
        System.out.println("clear only the view " + view.isEmpty() + " " + view.size() + " "
                + root + " " + view.pollFirst() + " " + view.pollLast());
        outcome("empty first", view::first);
    }

    private static void nullableBounds() {
        Comparator<Integer> ordering = (left, right) -> {
            if (left == null) return right == null ? 0 : -1;
            if (right == null) return 1;
            return Integer.compare(left, right);
        };
        TreeSet<Integer> root = new TreeSet<>(ordering);
        root.addAll(Arrays.asList(null, 0, 1, 2));
        NavigableSet<Integer> nulls = root.headSet(null, true);
        NavigableSet<Integer> numbers = root.tailSet(null, false);
        System.out.println("nullable " + nulls + " " + numbers + " " + nulls.first() + " " + nulls.size());
        System.out.println("poll null " + nulls.pollFirst() + " " + nulls.isEmpty() + " " + root);
        root.add(null);
        System.out.println("nullable reverse " + numbers.descendingSet() + " "
                + numbers.descendingSet().tailSet(null, false));
        outcome("null excluded", () -> numbers.add(null));
    }

    private static void manyRanges() {
        TreeSet<Integer> root = new TreeSet<>();
        for (int index = -300; index <= 300; index += 3) root.add(index);
        long digest = 0;
        for (int index = -315; index <= 315; index += 5) {
            NavigableSet<Integer> view = root.subSet(index, true, index + 17, index % 2 == 0);
            digest = digest * 31 + view.size();
            for (Integer value : view.descendingSet()) digest = digest * 33 + value;
            Integer first = view.ceiling(index - 4);
            Integer last = view.floor(index + 25);
            digest = digest * 37 + (first == null ? 17 : first);
            digest = digest * 39 + (last == null ? 19 : last);
            if (index % 3 == 0) view.pollLast();
            digest = digest * 41 + view.size();
        }
        System.out.println("many ranges " + root.size() + " " + digest);
    }

    private static void bulkRemoval() {
        Comparator<Integer> absolute = (left, right) -> Integer.compare(Math.abs(left), Math.abs(right));
        TreeSet<Integer> root = new TreeSet<>(absolute);
        root.addAll(Arrays.asList(0, 1, 2, 3, 4, 5));
        NavigableSet<Integer> view = root.subSet(1, true, 4, true);
        boolean small = view.removeAll(Collections.singleton(-2));
        boolean large = view.removeAll(Arrays.asList(-1, -3, -4, 99));
        System.out.println("bulk " + small + " " + large + " " + view + " " + root);
    }

    public static void main(String[] args) {
        boundaries();
        cursors();
        nullableBounds();
        manyRanges();
        bulkRemoval();
    }
}

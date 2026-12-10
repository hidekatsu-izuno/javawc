import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.NavigableSet;
import java.util.PriorityQueue;
import java.util.SortedSet;
import java.util.TreeSet;

public final class TreeSetProbe {
    private static final class Counting implements Comparator<Integer> {
        int calls;

        public int compare(Integer left, Integer right) {
            calls++;
            return Integer.compare(left, right);
        }
    }

    private static void outcome(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + " ok");
        } catch (RuntimeException failure) {
            System.out.println(name + " " + failure.getClass().getSimpleName());
        }
    }

    private static void constructors() {
        Counting ordering = new Counting();
        TreeSet<Integer> source = new TreeSet<>(ordering);
        source.addAll(Arrays.asList(12, 4, 7, 9, 5, 12, 15, 0, 2, 1, 3));
        System.out.println("source " + source + " " + source.size() + " " + source.first() + " " + source.last());
        ordering.calls = 0;
        TreeSet<Integer> copy = new TreeSet<>((SortedSet<Integer>) source);
        TreeSet<Integer> bulk = new TreeSet<>(ordering);
        boolean added = bulk.addAll(source);
        @SuppressWarnings("unchecked")
        TreeSet<Integer> clone = (TreeSet<Integer>) source.clone();
        PriorityQueue<Integer> fromSorted = new PriorityQueue<>((SortedSet<Integer>) source);
        System.out.println("sorted copies " + ordering.calls + " " + added + " "
                + (copy.comparator() == ordering) + " " + (clone.comparator() == ordering) + " "
                + (fromSorted.comparator() == ordering) + " " + clone.equals(copy));
        source.remove(7);
        bulk.clear();
        System.out.println("independent " + source.contains(7) + " " + copy.contains(7)
                + " " + clone.contains(7) + " " + bulk.isEmpty() + " " + fromSorted.peek());
        TreeSet<String> natural = new TreeSet<>(Arrays.asList("z", "a", "a", "m"));
        System.out.println("natural " + natural + " " + natural.comparator()
                + " " + Arrays.toString(natural.toArray(new String[0])));
    }

    private static void viewsAndCursors() {
        TreeSet<Integer> set = new TreeSet<>(Arrays.asList(3, 2, 6, 1, 5, 7, 4));
        NavigableSet<Integer> reverse = set.descendingSet();
        System.out.println("directions " + set + " " + reverse + " " + reverse.descendingSet());
        System.out.println("navigation " + set.lower(3) + " " + set.floor(3) + " "
                + set.ceiling(3) + " " + set.higher(3) + " / " + reverse.lower(3) + " "
                + reverse.floor(3) + " " + reverse.ceiling(3) + " " + reverse.higher(3));
        System.out.println("comparators " + (reverse.comparator().compare(1, 2) > 0)
                + " " + (reverse.descendingSet().comparator() == null));
        Iterator<Integer> stale = reverse.iterator();
        reverse.add(8);
        outcome("stale", stale::next);
        Iterator<Integer> it = set.iterator();
        outcome("remove before next", it::remove);
        List<Integer> ascending = new ArrayList<>();
        while (it.hasNext()) {
            int value = it.next();
            ascending.add(value);
            if ((value & 1) == 0) it.remove();
        }
        outcome("beyond end", it::next);
        outcome("remove twice", it::remove);
        List<Integer> descending = new ArrayList<>();
        Iterator<Integer> down = set.descendingIterator();
        while (down.hasNext()) {
            int value = down.next();
            descending.add(value);
            if (value != 3) down.remove();
        }
        System.out.println("iteration " + ascending + " " + descending + " " + set);
        System.out.println("poll " + reverse.pollLast() + " " + reverse.pollFirst() + " " + set.isEmpty());
        outcome("empty first", set::first);
        TreeSet<Integer> viewCopy = new TreeSet<>((SortedSet<Integer>) reverse);
        reverse.add(9);
        set.add(4);
        System.out.println("live " + reverse + " " + viewCopy + " " + reverse.first());
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    private static void keySemantics() {
        TreeSet raw = new TreeSet();
        outcome("null contains", () -> raw.contains(null));
        outcome("not comparable", () -> raw.add(new Object()));
        System.out.println("empty navigation " + raw.lower(null));
        Comparator<Integer> ordering = (left, right) -> {
            if (left == null) return right == null ? 0 : -1;
            if (right == null) return 1;
            return Integer.compare(Math.abs(left), Math.abs(right));
        };
        TreeSet<Integer> set = new TreeSet<>(ordering);
        System.out.println("equivalence " + set.add(0) + " " + set.add(5) + " " + set.add(-5)
                + " " + set.contains(-5) + " " + set.add(null) + " " + set.first() + " " + set);
        System.out.println("null key " + set.pollFirst() + " " + set.size() + " " + set.remove(-5) + " " + set);
        SortedSet<Integer> wrapped = Collections.unmodifiableSortedSet(set);
        System.out.println("wrapped " + wrapped.first() + " " + wrapped.last()
                + " " + (wrapped.comparator() == ordering));
        System.out.println("absolute " + Math.abs(Integer.MIN_VALUE) + " "
                + StrictMath.abs(-4294967296L) + " " + Math.abs(Long.MIN_VALUE));
    }

    private static void mutations() {
        Counting ordering = new Counting();
        TreeSet<Integer> set = new TreeSet<>(ordering);
        int n = 2048;
        for (int index = 0; index < n; index++) set.add(index);
        boolean smallInsertCost = ordering.calls < n * 24;
        ordering.calls = 0;
        long digest = 0;
        for (int index = 0; index < n; index++) {
            int key = (index * 1023 + 879) & (n - 1);
            if (!set.contains(key) || !set.remove(key) || set.contains(key)) throw new AssertionError();
            Integer floor = set.floor(key);
            Integer ceiling = set.ceiling(key);
            digest = digest * 31 + (floor == null ? -7 : floor);
            digest = digest * 37 + (ceiling == null ? -11 : ceiling);
            if ((key & 3) == 0) set.add(key + n);
        }
        boolean smallMutationCost = ordering.calls < n * 110;
        long ordered = 0;
        int previous = -1;
        for (Integer value : set) {
            if (value <= previous) throw new AssertionError();
            ordered = ordered * 33 + value;
            previous = value;
        }
        System.out.println("balance " + smallInsertCost + " " + smallMutationCost
                + " " + set.size() + " " + set.first() + " " + set.last() + " " + digest + " " + ordered);
    }

    public static void main(String[] args) {
        constructors();
        viewsAndCursors();
        keySemantics();
        mutations();
    }
}

import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.NavigableSet;
import java.util.SortedSet;
import java.util.TreeSet;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class CheckedSortedSetProbe {
    public static void main(String[] args) throws NoSuchMethodException {
        Comparator<String> comparator = Comparator.naturalOrder();
        TreeSet<String> backing = new TreeSet<>(comparator);
        backing.addAll(Arrays.asList("a", "c", "e", "g", "i"));
        SortedSet<String> sorted = Collections.checkedSortedSet(backing, String.class);
        SortedSet<String> middle = sorted.subSet("b", "h");
        System.out.println("sorted " + sorted.getClass().getName() + " " + (sorted instanceof NavigableSet)
                + " " + (sorted.comparator() == comparator) + " " + sorted.first() + " " + sorted.last());
        System.out.println("sorted views " + middle + " " + sorted.headSet("e") + " " + sorted.tailSet("e"));
        System.out.println("sorted type " + middle.getClass().getName() + " " + (middle instanceof NavigableSet));
        outcome("sorted wrong type", () -> ((SortedSet) middle).add(3));
        outcome("sorted batch type", () -> ((SortedSet) middle).addAll(Arrays.asList("d", 3)));
        outcome("sorted outside", () -> middle.add("z"));
        middle.add("d");
        backing.remove("e");
        System.out.println("sorted live " + middle + " " + backing);

        NavigableSet<String> navigable = Collections.checkedNavigableSet(backing, String.class);
        System.out.println("navigable " + navigable.getClass().getName() + " " + navigable.lower("d")
                + " " + navigable.floor("d") + " " + navigable.ceiling("e") + " " + navigable.higher("g"));
        SortedSet<String> legacy = navigable.subSet("c", "i");
        System.out.println("legacy " + legacy + " " + (legacy instanceof NavigableSet)
                + " " + navigable.headSet("c") + " " + navigable.tailSet("g"));
        System.out.println("inclusive " + navigable.subSet("c", false, "g", true)
                + " " + navigable.headSet("c", true) + " " + navigable.tailSet("g", false));
        NavigableSet<String> reversed = navigable.descendingSet();
        outcome("descending wrong type", () -> ((NavigableSet) reversed).add(3));
        outcome("legacy wrong type", () -> ((SortedSet) legacy).add(3));
        reversed.add("h");
        Iterator<String> descending = navigable.descendingIterator();
        System.out.println("descending iterator " + descending.getClass().getName() + " " + descending.next());
        descending.remove();
        System.out.println("ends " + reversed.pollFirst() + " " + reversed.pollLast() + " " + navigable);
        System.out.println("factories " + Collections.class.getMethod("checkedSortedSet", SortedSet.class, Class.class)
                .toGenericString());
        System.out.println("factories " + Collections.class.getMethod("checkedNavigableSet", NavigableSet.class, Class.class)
                .toGenericString());
        backingDispatch();
    }

    private static void backingDispatch() {
        ObservedTree backing = new ObservedTree();
        backing.addAll(Arrays.asList("a", "b", "c"));
        NavigableSet<String> checked = Collections.checkedNavigableSet(backing, String.class);
        System.out.println("legacy backing dispatch " + checked.subSet("a", "c") + " "
                + backing.legacySubsets + " " + backing.explicitSubsets);
        System.out.println("descending backing dispatch " + checked.descendingIterator().next() + " "
                + backing.descendingSets + " " + backing.descendingIterators);
    }

    static final class ObservedTree extends TreeSet<String> {
        int legacySubsets;
        int explicitSubsets;
        int descendingSets;
        int descendingIterators;

        @Override public SortedSet<String> subSet(String from, String to) {
            legacySubsets++;
            return super.subSet(from, to);
        }

        @Override public NavigableSet<String> subSet(String from, boolean lower, String to, boolean upper) {
            explicitSubsets++;
            return super.subSet(from, lower, to, upper);
        }

        @Override public NavigableSet<String> descendingSet() {
            descendingSets++;
            return super.descendingSet();
        }

        @Override public Iterator<String> descendingIterator() {
            descendingIterators++;
            return super.descendingIterator();
        }
    }

    static void outcome(String name, Runnable test) {
        try {
            test.run();
            System.out.println(name + " succeeded");
        } catch (RuntimeException expected) {
            System.out.println(name + " " + expected.getClass().getSimpleName());
        }
    }
}

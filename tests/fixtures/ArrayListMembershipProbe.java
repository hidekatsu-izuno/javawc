import java.util.AbstractCollection;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.function.Predicate;

public final class ArrayListMembershipProbe {
    private static final class Marker extends RuntimeException {}

    private static final class TrackedList extends ArrayList<Integer> {
        int version() { return modCount; }
    }

    private static final class Membership extends AbstractCollection<Integer> {
        private final Predicate<Object> predicate;

        Membership(Predicate<Object> predicate) { this.predicate = predicate; }

        @Override public int size() { return 0; }
        @Override public Iterator<Integer> iterator() { throw new Marker(); }
        @Override public boolean contains(Object value) { return predicate.test(value); }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        TrackedList root = new TrackedList();
        root.addAll(Arrays.asList(1, 2, null, 2, 3, 4));
        Iterator<Integer> before = root.iterator();
        int version = root.version();
        System.out.println("remove " + root.removeAll(Arrays.asList(null, 2))
                + " " + root + " version " + (root.version() - version));
        outcome("old iterator", () -> before.next());
        Iterator<Integer> noChange = root.iterator();
        System.out.println("self retain " + root.retainAll(root) + " " + noChange.next());
        System.out.println("retain " + root.retainAll(Arrays.asList(1, 4)) + " " + root);
        System.out.println("self remove " + root.removeAll(root) + " " + root);
        outcome("null remove", () -> root.removeAll(null));
        outcome("null retain", () -> root.retainAll(null));

        Marker marker = new Marker();
        root.addAll(Arrays.asList(10, 20, 30, 40, 50));
        int previousVersion = root.version();
        List<Integer> beforeFailure = root.subList(0, 2);
        List<Object> visits = new ArrayList<>();
        try {
            root.removeAll(new Membership(value -> {
                visits.add(value);
                if (value.equals(40)) throw marker;
                return value.equals(10) || value.equals(30);
            }));
        } catch (Marker failure) {
            System.out.println("remove error identity " + (failure == marker));
        }
        System.out.println("remove failure " + root + " visits " + visits + " version "
                + (root.version() - previousVersion));
        outcome("failure old view", () -> beforeFailure.size());

        ArrayList<Integer> range = new ArrayList<>(Arrays.asList(0, 1, 2, 3, 4, 5, 6, 7));
        List<Integer> parent = range.subList(1, 7);
        List<Integer> nested = parent.subList(1, 5);
        List<Integer> sibling = parent.subList(0, 1);
        System.out.println("range retain " + nested.retainAll(Arrays.asList(3, 5))
                + " " + range + " " + parent + " " + nested);
        outcome("range sibling", () -> sibling.size());
        System.out.println("range no change " + nested.removeAll(Collections.singleton(99))
                + " " + nested);
        List<Integer> failing = parent.subList(0, 4);
        outcome("range error", () -> failing.retainAll(new Membership(value -> {
            if (value.equals(5)) throw marker;
            return value.equals(3);
        })));
        System.out.println("range failure " + range);
        outcome("failed range view", () -> failing.size());

        ArrayList<Integer> reentrant = new ArrayList<>(Arrays.asList(1, 2, 3));
        System.out.println("replace during scan " + reentrant.removeAll(new Membership(value -> {
            if (value.equals(2)) reentrant.set(1, 20);
            return value.equals(1);
        })) + " " + reentrant);
    }
}

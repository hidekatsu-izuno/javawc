import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;

public class ArrayListSubListProbe {
    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " unexpectedly succeeded");
        } catch (RuntimeException exception) {
            System.out.println(label + " " + exception.getClass().getSimpleName()
                    + " " + exception.getMessage());
        }
    }

    public static void main(String[] args) {
        ArrayList<String> root = new ArrayList<>(Arrays.asList("zero", "one", "two", "three", "four", "five"));
        List<String> parent = root.subList(1, 5);
        List<String> child = parent.subList(1, 3);
        List<String> sibling = parent.subList(0, 1);
        List<String> independent = root.subList(5, 6);
        Iterator<String> rootIterator = root.iterator();
        System.out.println(parent.getClass().getName() + " " + (parent instanceof RandomAccess));

        root.set(2, "TWO");
        System.out.println("shared set " + child.get(0) + " " + child.set(1, "THREE")
                + " " + root.get(3) + " " + rootIterator.next());
        child.addAll(1, Arrays.asList(null, "TWO"));
        System.out.println("insert " + root + " " + parent + " " + child);
        System.out.println("search " + child.indexOf("TWO") + " " + child.lastIndexOf("TWO")
                + " " + child.contains(null) + " " + child.indexOf("one"));
        failure("sibling", () -> sibling.size());
        failure("independent", () -> independent.get(0));
        failure("root iterator", () -> rootIterator.next());

        String[] exact = child.toArray(new String[0]);
        String[] oversized = {"a", "b", "c", "d", "e", "f"};
        System.out.println("arrays " + Arrays.toString(child.toArray()) + " "
                + Arrays.toString(exact) + " " + (child.toArray(oversized) == oversized)
                + " " + Arrays.toString(oversized));

        ListIterator<String> iterator = child.listIterator(child.size());
        System.out.println("iterator " + iterator.previousIndex() + " " + iterator.previous());
        iterator.set("last");
        iterator.add("new");
        System.out.println("iterator next " + iterator.nextIndex() + " " + iterator.next());
        iterator.remove();
        System.out.println("iterator edits " + child + " " + parent + " " + root);
        failure("iterator end", () -> iterator.next());

        child.clear();
        System.out.println("clear " + root + " " + parent + " " + child);
        child.add("again");
        System.out.println("empty insertion " + root + " " + parent + " " + child);
        System.out.println("object removal " + child.remove("again") + " " + root);
        List<String> empty = parent.subList(0, 0);
        List<String> invalidated = root.subList(0, 0);
        empty.clear();
        failure("empty clear", () -> invalidated.size());

        failure("negative start", () -> root.subList(-1, 1));
        failure("end too high", () -> parent.subList(0, 3));
        failure("reversed", () -> parent.subList(2, 1));
        failure("negative element", () -> parent.get(-1));
        failure("bad insertion", () -> parent.add(3, "bad"));
        Iterator<String> saved = parent.iterator();
        root.add("tail");
        System.out.println("stale hasNext " + saved.hasNext() + " "
                + parent.addAll(Collections.emptyList()));
        failure("stale get", () -> parent.get(0));
        failure("stale iterator next", () -> saved.next());
        failure("stale nested", () -> parent.subList(0, 1).size());
        failure("stale iterator creation", () -> parent.listIterator(-1));
        try {
            parent.clear();
            throw new AssertionError("stale view accepted clear");
        } catch (ConcurrentModificationException expected) {
            System.out.println("stale clear " + root);
        }
        List<String> lastCallback = root.subList(0, 1);
        failure("forEachRemaining", () -> lastCallback.iterator().forEachRemaining(item -> root.add(item)));
    }
}

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;
import java.util.SequencedCollection;
import java.util.stream.Collectors;

public final class ReversedLinkedListProbe {
    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        LinkedList<String> root = new LinkedList<>(Arrays.asList("a", "b", null, "b"));
        LinkedList<String> reversed = root.reversed();
        Deque<String> deque = root;
        List<String> list = root;
        SequencedCollection<String> sequenced = root;
        System.out.println("type " + reversed.getClass().getName());
        System.out.println("bridges " + (deque.reversed() instanceof LinkedList)
                + " " + (list.reversed() instanceof LinkedList)
                + " " + (sequenced.reversed() instanceof LinkedList)
                + " " + (reversed.reversed() == root));
        System.out.println("inverse through interfaces "
                + (((Deque<String>) reversed).reversed() == root)
                + " " + (((List<String>) reversed).reversed() == root)
                + " " + (((SequencedCollection<String>) reversed).reversed() == root));
        System.out.println("initial " + reversed + " " + reversed.getFirst() + " "
                + reversed.getLast() + " " + reversed.indexOf("b") + " " + reversed.lastIndexOf("b"));
        reversed.offerFirst("front");
        reversed.offerLast("back");
        reversed.push(null);
        System.out.println("ends " + reversed.element() + " " + reversed.peekLast() + " "
                + reversed.pop() + " " + reversed.pollLast() + " " + reversed);
        System.out.println("occurrences " + reversed.removeFirstOccurrence("b")
                + " " + reversed.removeLastOccurrence("b") + " " + root);
        reversed.addAll(1, List.of("x", "y"));
        reversed.set(0, "F");
        reversed.add("tail");
        System.out.println("list edits " + reversed + " " + root);
        ListIterator<String> iterator = reversed.listIterator(1);
        System.out.println("next " + iterator.next() + " " + iterator.previous());
        iterator.add("between");
        System.out.println("iterator add " + iterator.nextIndex() + " " + iterator.next());
        List<String> down = new ArrayList<>();
        reversed.descendingIterator().forEachRemaining(down::add);
        System.out.println("descending " + down);
        Iterator<String> stale = reversed.iterator();
        root.offerLast("new");
        outcome("stale", () -> stale.next());
        System.out.println("array " + Arrays.toString(reversed.toArray(String[]::new))
                + " " + reversed.stream().map(value -> String.valueOf(value)).collect(Collectors.joining("|")));
        System.out.println("object " + reversed.equals(new ArrayList<>(reversed)) + " "
                + (reversed.hashCode() == new ArrayList<>(reversed).hashCode()));
        LinkedList<String> clone = (LinkedList<String>) reversed.clone();
        clone.offerFirst("clone");
        System.out.println("clone " + (clone != reversed) + " " + root.getLast() + " " + clone);
        reversed.clear();
        System.out.println("empty " + root.isEmpty() + " " + reversed.pollFirst()
                + " " + reversed.pollLast());
        outcome("empty remove", () -> reversed.remove());

        if (args.length != 0) testRanges();
    }

    private static void testRanges() {
        LinkedList<String> root = new LinkedList<>(List.of("a", "b", "c", "d", "e", "f"));
        List<String> view = root.reversed().subList(1, 5);
        List<String> child = view.subList(1, 3);
        List<String> sibling = view.subList(0, 1);
        System.out.println("range " + view + " " + child + " " + (view instanceof RandomAccess));
        child.addAll(1, List.of("x", "y"));
        System.out.println("range add " + root + " " + view + " " + child);
        outcome("stale sibling", () -> sibling.size());
        ListIterator<String> cursor = child.listIterator(1);
        System.out.println("range read " + cursor.next() + " " + cursor.previousIndex());
        cursor.remove();
        cursor.add("z");
        System.out.println("range iterator " + root + " " + view + " " + child);
        System.out.println("range search " + child.indexOf("z") + " " + child.lastIndexOf("z"));
        System.out.println("range array " + Arrays.toString(child.toArray(new String[0])));
        child.clear();
        System.out.println("range clear " + root + " " + view + " " + child);
        root.add("outside");
        outcome("stale range", () -> view.get(0));
    }
}

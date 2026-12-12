import java.util.*;

public class LinkedHashSetSequenceProbe {
    private static final class TrackingSet extends LinkedHashSet<String> {
        @Override public void addLast(String value) {
            System.out.println("last " + value);
            super.addLast(value);
        }
    }

    public static void main(String[] args) {
        LinkedHashMap<String, Boolean> map = new LinkedHashMap<>();
        SequencedCollection<String> keys = Collections.newSequencedSetFromMap(map);
        keys.addFirst("x");
        keys.addLast("y");
        keys.reversed().addFirst("z");
        System.out.println(map + "/" + keys.reversed().removeLast());
        System.out.println(map);

        LinkedHashSet<String> set = new TrackingSet();
        SequencedSet<String> view = set.reversed();
        SequencedCollection<String> sequence = view;
        System.out.println(sequence.reversed() == set);
        System.out.println(view.getClass().getName());
        set.add("a");
        set.add("b");
        set.addFirst("c");
        set.addLast("a");
        System.out.println(set + "/" + view);
        System.out.println(view.getFirst() + "/" + view.getLast());
        view.addFirst("b");
        view.addLast(null);
        System.out.println(view.add("c"));
        System.out.println(view.add("d"));
        System.out.println(Arrays.toString(view.toArray()));
        System.out.println(Arrays.toString(view.toArray(new String[7])));
        System.out.println(view.removeLast() == null);
        System.out.println(view.removeFirst());
        Iterator<String> it = view.iterator();
        System.out.println(it.next());
        it.remove();
        System.out.println(set + "/" + view);
        System.out.println(view.contains("c"));
        System.out.println(view.remove("a"));
        System.out.println(set);
        view.clear();
        System.out.println(view.isEmpty());
        try {
            view.removeFirst();
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println("empty");
        }
    }
}

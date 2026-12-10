import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;
import java.util.SequencedCollection;
import java.util.stream.Collectors;

public final class ReversedListProbe {
    private static final class SimpleList extends AbstractList<String> {
        private final ArrayList<String> data = new ArrayList<>();

        @Override public int size() { return data.size(); }
        @Override public String get(int index) { return data.get(index); }
        @Override public void add(int index, String value) {
            data.add(index, value);
            modCount++;
        }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName()
                    + " " + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        ArrayList<String> backing = new ArrayList<>(Arrays.asList("a", "b", null, "b"));
        List<String> reversed = backing.reversed();
        System.out.println("identity " + (reversed.reversed() == backing) + " "
                + (((SequencedCollection<String>) reversed).reversed() == backing)
                + " " + (reversed instanceof RandomAccess));
        System.out.println("ends " + reversed.getFirst() + " " + reversed.getLast()
                + " indices " + reversed.indexOf("b") + " " + reversed.lastIndexOf("b")
                + " null " + reversed.indexOf(null) + " " + reversed.lastIndexOf("missing"));
        backing.add("out");
        System.out.println("visible " + reversed.set(0, "changed") + " " + reversed);
        reversed.addFirst("front");
        reversed.addLast("back");
        reversed.add(1, "middle");
        System.out.println("edits " + backing + " " + reversed.remove("b")
                + " " + reversed.removeLast() + " " + reversed);
        outcome("get bounds", () -> reversed.get(-1));
        outcome("add bounds", () -> reversed.add(99, "ignored"));
        outcome("range bounds", () -> reversed.subList(3, 1));

        List<String> nested = reversed.subList(1, 4);
        System.out.println("range " + nested + " " + (nested instanceof RandomAccess));
        nested.addAll(1, Arrays.asList("x", "y"));
        System.out.println("range add " + nested + " " + reversed + " " + backing);
        System.out.println("range inverse " + nested.reversed());
        nested.clear();
        System.out.println("range clear " + nested.size() + " " + reversed + " " + backing);

        ArrayList<String> aliases = new ArrayList<>(Arrays.asList("c", "b", "a"));
        List<String> view = aliases.reversed();
        System.out.println("aliased add " + view.addAll(1, view) + " " + view + " " + aliases);
        System.out.println("empty add " + view.addAll(Collections.emptyList()));
        ListIterator<String> listCursor = view.listIterator(2);
        System.out.println("cursor " + listCursor.nextIndex() + " " + listCursor.previousIndex()
                + " " + listCursor.next() + " " + listCursor.previous());
        listCursor.set("set");
        listCursor.add("insert");
        System.out.println("cursor add " + listCursor.nextIndex() + " " + listCursor.next() + " " + view);
        listCursor.remove();
        Iterator<String> cursor = view.iterator();
        System.out.println("iterator removal " + cursor.next());
        cursor.remove();
        System.out.println("remaining " + view);
        aliases.add("new");
        outcome("stale iterator", () -> cursor.next());

        String[] target = {"leave", "leave", "leave", "leave", "leave", "leave", "leave", "leave"};
        System.out.println("array " + Arrays.toString(view.toArray()));
        System.out.println("typed reuse " + (view.toArray(target) == target) + " " + Arrays.toString(target));
        String[] generated = view.toArray(n -> new String[n]);
        System.out.println("generated " + generated.getClass().getName() + " " + Arrays.toString(generated));
        System.out.println("stream " + view.stream().collect(Collectors.joining("|")));

        List<Integer> numbers = new ArrayList<>(Arrays.asList(3, 1, 2));
        List<Integer> descending = numbers.reversed();
        descending.sort(null);
        System.out.println("natural sort " + descending + " " + numbers);
        descending.sort((x, y) -> Integer.compare(y, x));
        List<Integer> visits = new ArrayList<>();
        descending.replaceAll(value -> { visits.add(value); return value * 2; });
        System.out.println("replace order " + visits + " " + descending);
        visits.clear();
        descending.removeIf(value -> { visits.add(value); return value == 4; });
        System.out.println("remove order " + visits + " " + descending
                + " equals " + descending.equals(Arrays.asList(6, 2))
                + " hash " + descending.hashCode());

        List<String> immutable = List.of("one", "two").reversed();
        System.out.println("immutable " + Arrays.toString(immutable.toArray(new String[0]))
                + " " + (immutable instanceof RandomAccess));
        outcome("immutable bulk", () -> immutable.addAll(Collections.emptyList()));
        outcome("immutable set", () -> immutable.set(0, "ignored"));
        outcome("empty forEach", () -> new ArrayList<String>().reversed().forEach(null));

        List<String> fixed = Arrays.asList("left", "right");
        List<String> reversedFixed = fixed.reversed();
        reversedFixed.set(0, "new");
        System.out.println("fixed " + fixed + " " + Arrays.toString(reversedFixed.toArray(new String[0])));
        outcome("fixed insertion", () -> reversedFixed.addAll(Arrays.asList("extra")));

        List<String> linked = new LinkedList<>(Arrays.asList("left", "right"));
        List<String> reversedLinked = linked.reversed();
        reversedLinked.addAll(List.of("tail1", "tail2"));
        System.out.println("linked " + reversedLinked + " " + linked + " "
                + (reversedLinked.reversed() == linked) + " " + (reversedLinked instanceof RandomAccess));
        SimpleList custom = new SimpleList();
        custom.add("start");
        List<String> customView = custom.reversed();
        customView.addAll(0, Arrays.asList("one", "two"));
        System.out.println("custom " + customView + " " + custom + " " + (customView instanceof RandomAccess));
    }
}

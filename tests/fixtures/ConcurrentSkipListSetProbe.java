import java.util.Arrays;
import java.util.Collection;
import java.util.Comparator;
import java.util.Iterator;
import java.util.NavigableSet;
import java.util.SortedSet;
import java.util.TreeSet;
import java.util.concurrent.ConcurrentSkipListSet;

public final class ConcurrentSkipListSetProbe {
    private interface Step {
        Object run();
    }

    private static final class TaggedSet extends ConcurrentSkipListSet<Integer> {
        final String tag;

        TaggedSet(String tag) {
            this.tag = tag;
        }
    }

    private static void show(String label, Step action) {
        try {
            System.out.println(label + "=" + action.run());
        } catch (RuntimeException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws InterruptedException {
        ConcurrentSkipListSet<Integer> set = new ConcurrentSkipListSet<>(Arrays.asList(5, 1, 3, 3));
        show("order", () -> set + ":" + set.size() + ":" + set.comparator());
        show("ends", () -> set.first() + ":" + set.last());
        show("neighbors", () -> set.lower(3) + ":" + set.floor(3) + ":" + set.ceiling(2)
                + ":" + set.higher(3) + ":" + set.higher(5));
        show("conditional", () -> set.add(3) + ":" + set.add(4) + ":"
                + set.remove(2) + ":" + set.remove(4));
        show("equals", () -> set.equals(new TreeSet<>(Arrays.asList(3, 1, 5)))
                + ":" + set.equals(Arrays.asList(1, 3, 5))
                + ":" + set.equals(new java.util.HashSet<>(Arrays.asList("incompatible", 1, 3)))
                + ":" + set.equals(new java.util.HashSet<>(Arrays.asList(null, 1, 3))));
        show("contains", () -> set.contains(1) + ":" + set.contains(7) + ":" + set.hashCode());
        show("null-add", () -> set.add(null));
        show("null-contains", () -> set.contains(null));
        show("null-remove", () -> set.remove(null));
        show("bulk-partial", () -> set.removeAll(Arrays.asList(1, null, 3)));
        show("bulk-state", () -> set);
        set.add(1);

        Iterator<Integer> ascending = set.iterator();
        show("first-step", ascending::next);
        set.remove(3);
        set.add(7);
        show("weak-steps", () -> ascending.next() + ":" + ascending.next() + ":" + ascending.next());
        ascending.remove();
        show("weak-remove", () -> set);
        show("weak-remove-twice", () -> { ascending.remove(); return "unexpected"; });
        show("weak-exhausted", ascending::next);

        NavigableSet<Integer> reversed = set.descendingSet();
        show("reversed", () -> reversed + ":" + reversed.first() + ":" + reversed.last()
                + ":" + reversed.lower(1) + ":" + reversed.higher(5));
        show("mutate-through-reversed", () -> reversed.add(3) + ":" + set + ":" + reversed);
        show("poll-reversed", () -> reversed.pollFirst() + ":" + reversed.pollLast() + ":" + set);
        show("re-reverse", () -> reversed.descendingSet() + ":" + reversed.descendingIterator().next());
        show("reversed-type", () -> reversed instanceof ConcurrentSkipListSet);

        Comparator<Integer> order = (a, b) -> Integer.compare(b, a);
        SortedSet<Integer> source = new TreeSet<>(order);
        source.addAll(Arrays.asList(3, 5, 1));
        show("sorted-copy", () -> {
            ConcurrentSkipListSet<Integer> copy = new ConcurrentSkipListSet<>(source);
            return copy + ":" + (copy.comparator() == order);
        });
        show("unsorted-copy", () -> new ConcurrentSkipListSet<>((Collection<Integer>) source));
        show("tomcat-style", () -> {
            Comparator<String> comparator = Comparator.comparingInt(String::length)
                    .thenComparing(name -> name);
            ConcurrentSkipListSet<String> backlog = new ConcurrentSkipListSet<>(comparator);
            backlog.addAll(Arrays.asList("c", "bb", "aa", "a", "c"));
            Iterator<String> cursor = backlog.iterator();
            String first = cursor.next();
            cursor.remove();
            return first + ":" + backlog;
        });
        show("clone", () -> {
            TaggedSet original = new TaggedSet("tag");
            original.add(42);
            TaggedSet copy = (TaggedSet) original.clone();
            copy.add(99);
            return original + ":" + copy + ":" + copy.tag;
        });
        show("clone-descending", () -> {
            ConcurrentSkipListSet<Integer> copy = ((ConcurrentSkipListSet<Integer>) reversed).clone();
            copy.add(11);
            return copy + ":" + reversed;
        });
        set.clear();
        show("empty", () -> set.isEmpty() + ":" + set.pollFirst() + ":" + reversed.pollLast());
        show("empty-first", set::first);
    }
}

import java.util.AbstractSet;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.Spliterator;
import java.util.concurrent.CopyOnWriteArraySet;

public final class CopyOnWriteArraySetProbe {
    private interface Step {
        Object run();
    }

    private static void show(String label, Step action) {
        try {
            System.out.println(label + "=" + action.run());
        } catch (RuntimeException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws InterruptedException {
        CopyOnWriteArraySet<String> set = new CopyOnWriteArraySet<>(Arrays.asList("b", null, "a", "b"));
        show("ordered", () -> set + ":" + set.size() + ":" + set.contains(null));
        show("array", () -> Arrays.asList(set.toArray()) + ":" + Arrays.asList(set.toArray(new String[0])));
        show("array-with-tail", () -> Arrays.asList(set.toArray(new String[] {"0", "1", "2", "3", "4"})));
        show("equal", () -> set.equals(new LinkedHashSet<>(Arrays.asList("a", null, "b")))
                + ":" + set.equals(Arrays.asList("b", null, "a"))
                + ":" + set.containsAll(Arrays.asList("b", null, "b")));
        CopyOnWriteArraySet<String> left = new CopyOnWriteArraySet<>(Arrays.asList("start"));
        Set<String> right = new AbstractSet<String>() {
            @Override
            public Iterator<String> iterator() {
                left.add("after");
                return Arrays.asList("start").iterator();
            }

            @Override
            public int size() {
                return 1;
            }
        };
        show("equals-snapshot", () -> left.equals(right) + ":" + left);
        show("hash", set::hashCode);
        show("bulk", () -> set.addAll(Arrays.asList("c", "b", "c")) + ":"
                + set.addAll(Arrays.asList("a", null)) + ":"
                + set.removeAll(Arrays.asList("a", "z")) + ":"
                + set.retainAll(Arrays.asList("b", "c", null)) + ":" + set);
        Iterator<String> iterator = set.iterator();
        Spliterator<String> split = set.spliterator();
        show("split", () -> split.characteristics() + ":" + split.getExactSizeIfKnown());
        set.remove(null);
        set.add("d");
        List<String> seen = new ArrayList<>();
        iterator.forEachRemaining(seen::add);
        show("iterator-snapshot", () -> seen + ":" + set);
        show("iterator-remove", () -> { iterator.remove(); return "unexpected"; });
        List<String> divided = new ArrayList<>();
        Spliterator<String> firstPart = split.trySplit();
        firstPart.forEachRemaining(divided::add);
        split.forEachRemaining(divided::add);
        show("split-snapshot", () -> divided);
        List<String> callbacks = new ArrayList<>();
        set.forEach(value -> {
            callbacks.add(value);
            set.add("new");
        });
        show("foreach-snapshot", () -> callbacks + ":" + set);
        show("predicate", () -> set.removeIf(value -> value.length() > 1) + ":" + set);
        CopyOnWriteArraySet<String> copy = new CopyOnWriteArraySet<>(set);
        set.clear();
        show("copy", () -> set.isEmpty() + ":" + copy);
        show("null-source", () -> new CopyOnWriteArraySet<>((Collection<Object>) null));

        Set<Integer> shared = new CopyOnWriteArraySet<>();
        Runnable duplicates = () -> {
            for (int i = 0; i < 20; i++) {
                shared.add(i);
                Thread.yield();
            }
        };
        Thread first = new Thread(duplicates);
        Thread second = new Thread(duplicates);
        first.start();
        second.start();
        first.join();
        second.join();
        show("shared", () -> shared.size() + ":" + shared.contains(19));
    }
}

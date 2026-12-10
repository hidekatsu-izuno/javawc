import java.util.AbstractMap;
import java.util.Collection;
import java.util.Comparator;
import java.util.Iterator;
import java.util.Map;
import java.util.NavigableSet;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentNavigableMap;
import java.util.concurrent.ConcurrentSkipListMap;

public final class ConcurrentSortedMapProbe {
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
        ConcurrentNavigableMap<Integer, String> map = new ConcurrentSkipListMap<>();
        map.put(3, "three");
        map.put(1, "one");
        map.put(5, "five");
        show("order", () -> map.keySet() + ":" + map.values() + ":" + map.entrySet());
        show("edges", () -> map.firstKey() + ":" + map.lastKey() + ":"
                + map.firstEntry() + ":" + map.lastEntry());
        show("boundaries", () -> map.lowerKey(3) + ":" + map.floorEntry(3) + ":"
                + map.ceilingKey(4) + ":" + map.higherEntry(4) + ":" + map.higherKey(5));
        show("contains", () -> map.containsKey(3) + ":" + map.containsValue("one") + ":"
                + map.getOrDefault(7, "default") + ":" + map.getOrDefault(3, "other"));
        show("conditionals", () -> map.putIfAbsent(3, "other") + ":"
                + map.putIfAbsent(2, "two") + ":" + map.replace(2, "old", "changed") + ":"
                + map.replace(2, "two", "second") + ":" + map.replace(2, "two") + ":"
                + map.remove(3, "wrong") + ":" + map.remove(2, "two"));
        show("defaults", () -> map.computeIfAbsent(2, key -> key.toString()) + ":"
                + map.computeIfPresent(2, (k, v) -> v + v) + ":"
                + map.merge(2, "!", (old, added) -> old + added) + ":"
                + map.compute(2, (k, v) -> null) + ":" + map.get(2));
        show("immutable-entry", () -> map.firstEntry().setValue("bad"));
        show("immutable-iterator-entry", () -> map.entrySet().iterator().next().setValue("bad"));
        show("null-get", () -> map.get(null));
        show("null-key", () -> map.put(null, "bad"));
        show("null-value", () -> map.put(1, null));
        show("null-expected-remove", () -> map.remove(1, null));
        show("null-new-replace", () -> map.replace(1, "one", null));
        show("null-navigation", () -> map.ceilingEntry(null));
        show("null-contains-value", () -> map.containsValue(null));
        show("null-contains-view", () -> map.values().contains(null));
        show("null-remove-view", () -> map.values().remove(null));

        Collection<String> values = map.values();
        Iterator<String> cursor = values.iterator();
        show("weak-first", cursor::next);
        map.remove(3);
        map.put(7, "seven");
        show("weak-retained", cursor::next);
        show("weak-live", () -> cursor.next() + ":" + cursor.next() + ":" + cursor.hasNext());
        show("iterator-end", cursor::next);
        cursor.remove();
        show("iterator-remove", () -> map.containsKey(7));
        show("iterator-remove-twice", () -> { cursor.remove(); return "unexpected"; });

        NavigableSet<Integer> reverse = map.descendingKeySet();
        show("reverse", () -> reverse + ":" + reverse.first() + ":" + reverse.last() + ":"
                + reverse.lower(1) + ":" + reverse.higher(5) + ":" + reverse.descendingSet());
        show("view-compare", () -> Integer.signum(reverse.comparator().compare(5, 1)));
        show("view-poll", () -> reverse.pollFirst() + ":" + map.keySet());
        show("entry-remove", () -> map.entrySet().remove(new AbstractMap.SimpleEntry<>(1, "bad"))
                + ":" + map.entrySet().remove(new AbstractMap.SimpleEntry<>(1, "one")));
        show("empty", () -> map.isEmpty() + ":" + values.isEmpty() + ":" + map.pollLastEntry());

        Comparator<Integer> order = (a, b) -> Integer.compare(b, a);
        TreeMap<Integer, String> source = new TreeMap<>(order);
        source.put(1, "one");
        source.put(3, "three");
        ConcurrentSkipListMap<Integer, String> sorted = new ConcurrentSkipListMap<>(source);
        ConcurrentSkipListMap<Integer, String> natural = new ConcurrentSkipListMap<>((Map<Integer, String>) source);
        show("copies", () -> sorted.keySet() + ":" + natural.keySet() + ":" + (sorted.comparator() == order));
        show("put-all", () -> { map.putAll(source); return map.keySet(); });
        map.replaceAll((k, v) -> v + "!");
        show("replace-all", map::values);

        ConcurrentSkipListMap<Integer, Integer> shared = new ConcurrentSkipListMap<>();
        Runnable increase = () -> {
            for (int i = 0; i < 40; i++) {
                shared.merge(1, 1, Integer::sum);
                Thread.yield();
            }
        };
        Thread first = new Thread(increase);
        Thread second = new Thread(increase);
        first.start();
        second.start();
        first.join();
        second.join();
        show("shared", () -> shared.get(1) + ":" + shared.size());
    }
}

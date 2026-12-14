import java.util.Collections;
import java.util.Map;
import java.util.NavigableMap;
import java.util.NavigableSet;
import java.util.NoSuchElementException;
import java.util.TreeMap;

public class UnmodifiableNavigableProbe {
    private static void rejected(Runnable action) {
        try {
            action.run();
            throw new AssertionError("mutation did not fail");
        } catch (UnsupportedOperationException expected) {
            System.out.println("read only");
        }
    }

    private static void empty() {
        NavigableMap<String, Integer> map = Collections.emptyNavigableMap();
        NavigableSet<String> set = Collections.emptyNavigableSet();
        System.out.println(map.getClass().getName());
        System.out.println(set.getClass().getName());
        System.out.println(map == Collections.<String,Integer>emptySortedMap());
        System.out.println(set == Collections.<String>emptySortedSet());
        System.out.println(map.navigableKeySet() == set);
        System.out.println(map.size() + "/" + set.size() + "/" + set.isEmpty());
        System.out.println(map.firstEntry() == null && map.higherEntry("x") == null);
        System.out.println(set.floor("x") == null && set.ceiling("x") == null);
        System.out.println(map.descendingMap().isEmpty() && set.descendingSet().isEmpty());
        System.out.println(set.headSet("x", false).isEmpty() && map.tailMap("x", false).isEmpty());
        try { map.firstKey(); } catch (NoSuchElementException expected) { System.out.println("no keys"); }
        try { set.last(); } catch (NoSuchElementException expected) { System.out.println("no elements"); }
        rejected(() -> map.put("x", 1));
        rejected(() -> map.pollLastEntry());
        rejected(() -> set.add("x"));
        rejected(() -> set.pollFirst());
    }

    public static void main(String[] args) {
        empty();
        TreeMap<String, Integer> tree = new TreeMap<>();
        NavigableMap<String, Integer> view = Collections.unmodifiableNavigableMap(tree);
        System.out.println(view.getClass().getName());
        System.out.println(view == Collections.unmodifiableNavigableMap(view));
        System.out.println(view == Collections.unmodifiableSortedMap(view));
        System.out.println(view.lastEntry() == null);
        tree.put("a", 1);
        tree.put("c", 3);
        tree.put("e", 5);
        NavigableMap<String, Integer> sub = view.subMap("a", false, "e", true);
        NavigableSet<String> keys = sub.navigableKeySet();
        NavigableSet<String> descending = sub.descendingKeySet();
        tree.put("d", 4);
        System.out.println(keys.size() + "/" + keys.first() + "/" + descending.first());
        System.out.println(view.lowerKey("c") + "/" + view.floorKey("c") + "/"
                + view.ceilingKey("b") + "/" + view.higherKey("c"));
        System.out.println(view.lowerEntry("a") == null && view.higherEntry("e") == null);
        System.out.println(view.firstEntry().getKey() + "/" + view.lastEntry().getKey());
        System.out.println(view.lowerEntry("c").getValue() + "/" + view.floorEntry("c").getValue()
                + "/" + view.ceilingEntry("b").getValue() + "/" + view.higherEntry("c").getValue());
        System.out.println(view.headMap("d", true).lastKey());
        System.out.println(view.tailMap("c", false).firstKey());
        System.out.println(view.subMap("a", "e").lastKey());
        NavigableMap<String, Integer> reversed = sub.descendingMap();
        reversed.forEach((k, v) -> System.out.println(k + "=" + v));
        System.out.println(reversed.descendingMap().firstKey());
        Map.Entry<String, Integer> entry = reversed.firstEntry();
        System.out.println(entry.getClass().getName());
        System.out.println(entry.equals(tree.lastEntry()));
        rejected(() -> entry.setValue(6));
        rejected(() -> view.pollFirstEntry());
        rejected(() -> view.pollLastEntry());
        rejected(() -> sub.put("c", 7));
        rejected(() -> reversed.remove("c"));
        rejected(() -> keys.remove("c"));
        rejected(() -> descending.pollLast());
        System.out.println(tree.size() + "/" + tree.get("c"));
        try { Collections.unmodifiableNavigableMap(null); }
        catch (NullPointerException expected) { System.out.println("null map"); }
    }
}

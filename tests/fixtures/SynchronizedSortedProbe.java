import java.util.*;

public class SynchronizedSortedProbe {
    static void check(Object root, Collection<?> view) {
        System.out.println(view.getClass().getName() + " " + view);
        view.forEach(x -> {
            if (!Thread.holdsLock(root) || Thread.holdsLock(view))
                throw new AssertionError("wrong monitor");
        });
    }
    public static void main(String[] args) {
        TreeMap<String, String> data = new TreeMap<>();
        for (String x : Arrays.asList("a", "b", "c", "d")) data.put(x, x);
        SortedMap<String, String> sorted = Collections.synchronizedSortedMap(data);
        System.out.println(sorted.firstKey() + sorted.lastKey() + " " + sorted.comparator());
        check(sorted, sorted.headMap("d").tailMap("b").entrySet());
        check(sorted, sorted.subMap("b", "d").values());
        NavigableMap<String, String> map = Collections.synchronizedNavigableMap(data);
        System.out.println(map.getClass().getName() + " " + (map.keySet() == map.keySet()));
        System.out.println(map.lowerKey("b") + map.floorKey("b") + map.ceilingKey("b") + map.higherKey("b"));
        System.out.println(map.firstEntry() + " " + map.lastEntry() + " " + map.floorEntry("b"));
        System.out.println(map.lowerEntry("c") + " " + map.higherEntry("b") + " " + map.ceilingEntry("a"));
        check(map, map.keySet());
        check(map, map.descendingMap().headMap("b", true).navigableKeySet());
        check(map, map.navigableKeySet().headSet("c", true));
        check(map, map.descendingKeySet());
        check(map, map.subMap("a", false, "d", true).descendingMap().entrySet());
        check(map, map.headMap("d").tailMap("a").keySet());
        map.subMap("b", "d").compute("b", (k, v) -> Thread.holdsLock(map) ? "B" : "wrong");
        System.out.println(map.tailMap("b", true).pollFirstEntry() + " " + map.pollLastEntry() + " " + data);

        TreeSet<String> base = new TreeSet<>(Arrays.asList("a", "b", "c", "d"));
        SortedSet<String> ordered = Collections.synchronizedSortedSet(base);
        System.out.println(ordered.first() + ordered.last() + " " + ordered.comparator());
        check(ordered, ordered.subSet("a", "d").tailSet("b"));
        NavigableSet<String> set = Collections.synchronizedNavigableSet(base);
        check(set, set.headSet("c", true).descendingSet());
        check(set, set.subSet("a", "d"));
        check(set, set.tailSet("b", false));
        System.out.println(set.lower("b") + set.floor("b") + set.ceiling("b") + set.higher("b"));
        check(set, set.tailSet("b").headSet("d"));
        check(set, set.subSet("a", false, "d", true));
        System.out.println(set.descendingIterator().next());
        try {
            set.subSet("c", "a");
        } catch (IllegalArgumentException expected) {
            System.out.println("released=" + !Thread.holdsLock(set));
        }
        System.out.println(set.pollLast() + " " + set.pollFirst() + " " + set.descendingSet().pollFirst() + " " + base);
    }
}

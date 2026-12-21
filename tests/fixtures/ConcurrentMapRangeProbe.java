import java.util.NavigableMap;
import java.util.SortedMap;
import java.util.concurrent.ConcurrentNavigableMap;
import java.util.concurrent.ConcurrentSkipListMap;

public final class ConcurrentMapRangeProbe {
    public static void main(String[] args) {
        ConcurrentSkipListMap<Integer, String> map = new ConcurrentSkipListMap<>();
        map.put(1, "a");
        map.put(3, "c");
        map.put(5, "e");
        ConcurrentNavigableMap<Integer, String> range = map.subMap(1, false, 5, true);
        ConcurrentNavigableMap<Integer, String> reverse = range.descendingMap();
        System.out.println(range.getClass().getName() + ":" + (range instanceof ConcurrentSkipListMap));
        map.put(2, "b");
        range.putIfAbsent(4, "d");
        System.out.println(reverse.keySet() + ":" + map.get(4));
        System.out.println(reverse.lowerKey(3) + ":" + reverse.higherKey(3));
        System.out.println(reverse.headMap(3).values() + ":" + reverse.tailMap(3, true).values());
        System.out.println(map.headMap(3, true).keySet() + ":" + map.tailMap(3).keySet());
        System.out.println(map.subMap(2, 4).keySet());
        SortedMap<Integer, String> sorted = map;
        NavigableMap<Integer, String> nav = map;
        System.out.println(sorted.tailMap(4).size() + ":" + nav.descendingMap().firstKey());
        System.out.println(range.remove(1) + ":" + reverse.remove(3, "c") + ":" + map.keySet());
        try {
            range.put(1, "outside");
        } catch (IllegalArgumentException expected) {
            System.out.println("outside");
        }
        try {
            range.put(2, null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        map.computeIfAbsent(3, key -> "c");
        map.computeIfPresent(4, (key, value) -> value + "!");
        map.merge(2, "?", (left, right) -> left + right);
        map.compute(5, (key, value) -> null);
        map.replaceAll((key, value) -> value + key);
        map.forEach((key, value) -> System.out.println(key + "=" + value));
        ConcurrentSkipListMap<Integer, String> copy = map.clone();
        System.out.println(map.equals(copy) + ":" + map.getOrDefault(5, "_"));
        reverse.clear();
        System.out.println(range.isEmpty() + ":" + map.keySet() + ":" + copy.keySet());
    }
}

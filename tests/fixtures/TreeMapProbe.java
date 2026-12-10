import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.NavigableMap;
import java.util.NavigableSet;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;

public class TreeMapProbe {
    static final class Key implements Comparable<Key> {
        final String label;
        Key(String label) { this.label = label; }
        @Override public int compareTo(Key other) { return 0; }
        @Override public String toString() { return label; }
    }

    static final class Order implements Comparator<Integer> {
        int comparisons;
        @Override public int compare(Integer left, Integer right) {
            comparisons++;
            if (left == right) return 0;
            if (left == null) return -1;
            if (right == null) return 1;
            return Integer.compare(right, left);
        }
    }

    private static void print(String name, Object value) {
        System.out.println(name + "=" + value);
    }

    private static void error(String name, Runnable action) {
        try {
            action.run();
            print(name, "returned");
        } catch (RuntimeException failure) {
            print(name, failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        NavigableMap<Key, String> keyed = new TreeMap<>();
        Key original = new Key("original");
        Key equivalent = new Key("equivalent");
        keyed.put(original, "first");
        print("oldValue", keyed.put(equivalent, "updated"));
        Map.Entry<Key, String> snapshot = keyed.floorEntry(equivalent);
        Map.Entry<Key, String> live = keyed.entrySet().iterator().next();
        print("keyIdentity", snapshot.getKey() == original && live.getKey() == original);
        print("entryClasses", snapshot.getClass().getName() + "/" + live.getClass().getName());
        print("liveOldValue", live.setValue(null));
        print("snapshotAndLive", snapshot + "/" + live + "/" + keyed.containsKey(equivalent));
        print("keyLookup", keyed.get(equivalent) + "/" + keyed.getOrDefault(equivalent, "fallback"));
        error("snapshotWrite", () -> snapshot.setValue("no"));
        print("entryEquality", live.equals(new AbstractMap.SimpleEntry<>(original, null)));

        NavigableMap<Integer, String> map = new TreeMap<>();
        for (int key : new int[]{40, 20, 60, 10, 30, 50, 70, 25, 35, 27, 65, 80, 5}) {
            map.put(key, "v" + key);
        }
        Set<Integer> keys = map.keySet();
        Set<Map.Entry<Integer, String>> entries = map.entrySet();
        Collection<String> values = map.values();
        print("views", keys + "/" + values + "/" + entries);
        print("viewIdentity", keys == map.navigableKeySet() && entries == map.entrySet()
                && values == map.values());
        print("navigation", map.lowerKey(27) + "/" + map.floorEntry(26) + "/" + map.ceilingKey(26)
                + "/" + map.higherEntry(27) + "/" + map.firstKey() + "/" + map.lastEntry());
        print("missingNavigation", map.lowerEntry(5) + "/" + map.higherEntry(80));
        Map.Entry<Integer, String> polled = map.pollLastEntry();
        print("polled", polled + "/" + map.containsKey(80));
        error("polledWrite", () -> polled.setValue("no"));
        print("removeByView", keys.remove(40) + "/" + values.remove("v20") + "/"
                + entries.remove(new AbstractMap.SimpleImmutableEntry<>(60, "v60")));
        print("afterViewRemove", keys);

        Iterator<Map.Entry<Integer, String>> iterator = entries.iterator();
        error("prematureRemove", iterator::remove);
        Map.Entry<Integer, String> first = iterator.next();
        map.put(first.getKey(), "same mapping");
        print("valueUpdateKeepsIterator", iterator.next().getKey());
        iterator.remove();
        error("repeatedRemove", iterator::remove);
        List<Integer> remaining = new ArrayList<>();
        while (iterator.hasNext()) remaining.add(iterator.next().getKey());
        print("iteratorAfterRemove", remaining + "/" + keys);
        Iterator<String> stale = values.iterator();
        map.put(90, "v90");
        print("staleHasNext", stale.hasNext());
        error("staleNext", stale::next);

        List<Integer> reversed = new ArrayList<>();
        Iterator<Integer> descending = map.navigableKeySet().descendingIterator();
        while (descending.hasNext()) reversed.add(descending.next());
        print("descending", reversed);
        print("backedContains", values.contains("v90") + "/" + entries.contains(
                new AbstractMap.SimpleEntry<>(90, "v90")));
        print("copiedMap", new TreeMap<>((Map<Integer, String>) map).equals(map));

        Order order = new Order();
        NavigableMap<Integer, String> custom = new TreeMap<>(order);
        custom.put(1, "one");
        custom.put(null, "null-key");
        custom.put(3, "three");
        custom.put(2, null);
        NavigableSet<Integer> customKeys = custom.navigableKeySet();
        print("custom", customKeys + "/" + custom.get(null) + "/" + custom.floorKey(2)
                + "/" + customKeys.ceiling(2) + "/" + (customKeys.comparator() == order));
        order.comparisons = 0;
        TreeMap<Integer, String> sortedCopy = new TreeMap<>((SortedMap<Integer, String>) custom);
        print("sortedCopy", sortedCopy.keySet() + "/" + (sortedCopy.comparator() == order)
                + "/" + order.comparisons);
        TreeMap<Integer, String> bulkCopy = new TreeMap<>(order);
        bulkCopy.putAll(custom);
        print("sortedBulkCopy", bulkCopy.keySet() + "/" + order.comparisons);

        map.clear();
        print("clear", keys + "/" + values + "/" + entries + "/" + map.isEmpty() + "/" + map.firstEntry());
        error("emptyFirstKey", map::firstKey);
        error("naturalNull", () -> map.put(null, "bad"));
        error("emptyForeignKey", () -> map.containsKey(new Object()));
        map.put(2, "two");
        error("foreignKey", () -> map.get("bad"));
        print("afterBadKeys", Arrays.asList(map.firstKey(), map.lastKey()));
    }
}

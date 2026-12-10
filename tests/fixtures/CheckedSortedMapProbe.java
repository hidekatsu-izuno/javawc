import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.NavigableMap;
import java.util.NavigableSet;
import java.util.SortedMap;
import java.util.TreeMap;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class CheckedSortedMapProbe {
    public static void main(String[] args) throws NoSuchMethodException {
        Comparator<Integer> comparator = Comparator.naturalOrder();
        TreeMap<Integer, String> backing = new TreeMap<>(comparator);
        for (int key : new int[]{1, 3, 5, 7, 9}) backing.put(key, "v" + key);
        SortedMap<Integer, String> sorted = Collections.checkedSortedMap(backing, Integer.class, String.class);
        SortedMap<Integer, String> middle = sorted.subMap(3, 9);
        System.out.println("sorted " + sorted.getClass().getName() + " " + (sorted instanceof NavigableMap)
                + " " + (middle.comparator() == comparator) + " " + sorted.firstKey() + " " + sorted.lastKey());
        System.out.println("sorted views " + middle + " " + sorted.headMap(5) + " " + sorted.tailMap(7));
        outcome("sorted outside", () -> middle.put(10, "wrong range"));
        outcome("sorted wrong key", () -> ((Map) middle).put("wrong", "valid"));
        outcome("sorted wrong value", () -> ((Map) middle).put(4, 10));
        Map batch = new LinkedHashMap();
        batch.put(4, "valid");
        batch.put(5, 5);
        outcome("sorted bulk", () -> middle.putAll(batch));
        System.out.println("sorted no partial write " + backing);
        Map.Entry<Integer, String> live = middle.entrySet().iterator().next();
        outcome("sorted entry", () -> ((Map.Entry) live).setValue(5));
        live.setValue("three");
        middle.put(4, "four");
        System.out.println("sorted live " + backing);

        NavigableMap<Integer, String> checked = Collections.checkedNavigableMap(backing, Integer.class, String.class);
        SortedMap<Integer, String> legacy = checked.subMap(3, 9);
        System.out.println("legacy " + legacy.getClass().getName() + " " + (legacy instanceof NavigableMap) + " " + legacy);
        System.out.println("inclusive " + checked.subMap(3, false, 7, true) + " " + checked.headMap(3, true)
                + " " + checked.tailMap(7, false));
        System.out.println("navigation " + checked.lowerEntry(4) + " " + checked.floorKey(4) + " "
                + checked.ceilingEntry(6) + " " + checked.higherKey(7) + " " + checked.lowerEntry(1));
        Map.Entry<Integer, String> snapshot = checked.firstEntry();
        System.out.println("entry class " + snapshot.getClass().getName());
        outcome("navigation wrong entry type", () -> ((Map.Entry) snapshot).setValue(5));
        outcome("navigation typed snapshot", () -> snapshot.setValue("fixed"));
        NavigableMap<Integer, String> reversed = checked.descendingMap();
        System.out.println("reversed map " + reversed + " " + reversed.firstEntry() + " " + reversed.lastEntry()
                + " " + reversed.lowerKey(5) + " " + reversed.higherEntry(5));
        System.out.println("reversed bounds " + reversed.headMap(5) + " " + reversed.tailMap(5, false)
                + " " + reversed.subMap(9, true, 3, false));
        outcome("reversed wrong value", () -> ((Map) reversed).put(9, 5));
        reversed.put(6, "six");
        NavigableSet<Integer> keys = checked.descendingKeySet();
        System.out.println("key views " + checked.keySet().getClass().getName() + " " + keys + " "
                + keys.subSet(9, false, 3, true) + " " + keys.descendingSet());
        outcome("key type", () -> ((NavigableSet) keys).add("wrong"));
        Iterator<Integer> keyIterator = keys.iterator();
        System.out.println("key iterator " + keyIterator.next());
        keyIterator.remove();
        System.out.println("poll " + reversed.pollFirstEntry() + " " + checked.pollFirstEntry()
                + " " + new ArrayList<>(reversed.values()) + " " + backing);

        mutableEntry();
        System.out.println(Collections.class.getMethod("checkedSortedMap", SortedMap.class, Class.class, Class.class)
                .toGenericString());
        System.out.println(Collections.class.getMethod("checkedNavigableMap", NavigableMap.class, Class.class, Class.class)
                .toGenericString());
    }

    static void mutableEntry() {
        TreeMap<Integer, String> backing = new TreeMap<Integer, String>() {
            @Override public Map.Entry<Integer, String> firstEntry() {
                return isEmpty() ? null : entrySet().iterator().next();
            }
        };
        backing.put(2, "original");
        NavigableMap<Integer, String> checked = Collections.checkedNavigableMap(backing, Integer.class, String.class);
        Map.Entry<Integer, String> entry = checked.firstEntry();
        outcome("mutable entry wrong type", () -> ((Map.Entry) entry).setValue(8));
        entry.setValue("changed");
        System.out.println("mutable navigation entry " + backing);
    }

    static void outcome(String name, Runnable action) {
        try {
            action.run();
            System.out.println(name + " succeeded");
        } catch (RuntimeException expected) {
            System.out.println(name + " " + expected.getClass().getSimpleName());
        }
    }
}

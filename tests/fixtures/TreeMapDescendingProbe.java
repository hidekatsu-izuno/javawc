import java.util.ArrayList;
import java.util.Comparator;
import java.util.Iterator;
import java.util.Map;
import java.util.NavigableMap;
import java.util.SortedMap;
import java.util.TreeMap;

public final class TreeMapDescendingProbe {
    public static void main(String[] args) {
        TreeMap<Integer, String> source = new TreeMap<>();
        source.put(1, "lower");
        source.put(3, "duplicate");
        source.put(5, "middle");
        source.put(7, "duplicate");
        source.put(9, "upper");
        NavigableMap<Integer, String> descending = source.descendingMap();
        NavigableMap<Integer, String> range = descending.subMap(7, true, 3, true);
        NavigableMap<Integer, String> inverted = range.descendingMap();
        System.out.println("shapes " + descending.getClass().getName() + " " + inverted.getClass().getName());
        System.out.println("cache " + (source.descendingMap() == descending) + " " + (range.descendingMap() == inverted));
        System.out.println("order " + descending.comparator().compare(1, 9) + " " + (inverted.comparator() == null)
                + " " + descending.navigableKeySet() + " " + descending.descendingKeySet());
        System.out.println("nested " + range + " " + inverted + " " + range.lowerKey(5) + " " + range.higherKey(5));
        System.out.println("removed value " + descending.values().remove("duplicate") + " " + source);
        Iterator<Map.Entry<Integer, String>> iterator = range.entrySet().iterator();
        Map.Entry<Integer, String> first = iterator.next();
        first.setValue("changed");
        System.out.println("iterator " + first.getKey() + " " + iterator.next().getKey() + " " + range);
        iterator.remove();
        System.out.println("live " + new ArrayList<>(descending.values()) + " " + source);

        Comparator<Integer> order = Comparator.reverseOrder();
        TreeMap<Integer, Integer> custom = new TreeMap<>(order);
        for (int key : new int[]{1, 2, 3, 4, 5}) custom.put(key, key);
        NavigableMap<Integer, Integer> reverseCustom = custom.descendingMap();
        System.out.println("custom " + reverseCustom.comparator().compare(1, 5) + " "
                + reverseCustom.subMap(2, true, 4, true) + " " + reverseCustom.firstKey() + " "
                + (reverseCustom.descendingMap().comparator() == order));
        System.out.println("copy " + new TreeMap<>((SortedMap<Integer, Integer>) reverseCustom));
    }
}

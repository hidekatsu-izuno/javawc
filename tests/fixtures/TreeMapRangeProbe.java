import java.util.AbstractMap;
import java.util.Comparator;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.Map;
import java.util.NavigableMap;
import java.util.NoSuchElementException;
import java.util.SortedMap;
import java.util.TreeMap;

public final class TreeMapRangeProbe {
    private static String join(Iterator<?> elements) {
        StringBuilder text = new StringBuilder();
        while (elements.hasNext()) {
            if (text.length() != 0) text.append(',');
            text.append(elements.next());
        }
        return text.toString();
    }

    private static String keys(Map<?, ?> map) {
        return join(map.keySet().iterator());
    }

    private static void outside(String label, Runnable action) {
        try {
            action.run();
        } catch (IllegalArgumentException e) {
            System.out.println(label + "=" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        TreeMap<Integer, String> tree = new TreeMap<>();
        for (int n = 0; n < 8; n++) tree.put(n, "v" + n);
        SortedMap<Integer, String> sorted = tree;
        System.out.println("defaults=" + keys(sorted.headMap(2)) + ":"
            + keys(sorted.subMap(2, 5)) + ":" + keys(sorted.tailMap(5)));
        NavigableMap<Integer, String> range = tree.subMap(2, false, 6, false);
        System.out.println("bounds=" + keys(range) + ":" + range.size() + ":"
            + range.firstKey() + ":" + range.lastKey() + ":" + range.getClass().getName());
        System.out.println("outside-read=" + range.get(2) + ":" + range.get(6)
            + ":" + range.remove(7) + ":" + range.containsKey(2) + ":" + range.containsValue("v7"));
        System.out.println("values=" + join(range.values().iterator()) + ":"
            + join(range.navigableKeySet().descendingIterator()));
        System.out.println("navigate=" + range.floorKey(20) + ":" + range.ceilingKey(-1)
            + ":" + range.lowerKey(3) + ":" + range.higherKey(5) + ":"
            + range.navigableKeySet().floor(20));
        System.out.println("nested=" + keys(range.tailMap(2, false)) + ":"
            + keys(range.headMap(6, false)) + ":" + keys(range.subMap(4, true, 6, false)));
        outside("bad-low", () -> range.tailMap(2, true));
        outside("bad-high", () -> range.headMap(6, true));
        outside("bad-order", () -> tree.subMap(5, 2));
        outside("bad-put", () -> range.put(2, "outside"));
        System.out.println("mutable=" + range.put(4, "in") + ":" + tree.get(4));
        Map.Entry<Integer, String> first = range.entrySet().iterator().next();
        System.out.println("entry=" + first.setValue("live") + ":" + tree.get(3));
        try {
            range.firstEntry().setValue("immutable");
        } catch (UnsupportedOperationException e) {
            System.out.println("snapshot=immutable");
        }
        System.out.println("exact-projection="
            + range.entrySet().contains(new AbstractMap.SimpleEntry<>(6, "v6")) + ":"
            + range.entrySet().contains(new AbstractMap.SimpleEntry<>(4, "in")) + ":"
            + range.keySet().contains(6) + ":" + range.values().remove("v7"));
        Iterator<Integer> removing = range.keySet().iterator();
        int removed = removing.next();
        removing.remove();
        System.out.println("iterator-remove=" + removed + ":" + tree.containsKey(removed)
            + ":" + join(removing) + ":" + range.size());
        Iterator<String> stale = range.values().iterator();
        tree.put(9, "outside");
        try {
            stale.next();
        } catch (ConcurrentModificationException e) {
            System.out.println("fail-fast=ConcurrentModificationException");
        }
        Map.Entry<Integer, String> last = range.pollLastEntry();
        System.out.println("poll=" + last + ":" + keys(range) + ":" + tree.containsKey(last.getKey()));
        range.keySet().clear();
        System.out.println("clear=" + keys(tree) + ":" + range.isEmpty() + ":" + range.size());
        try {
            range.firstKey();
        } catch (NoSuchElementException e) {
            System.out.println("empty=NoSuchElementException");
        }
        tree.put(4, null);
        System.out.println("reborn=" + keys(range) + ":" + range.containsKey(4)
            + ":" + range.values().remove(null) + ":" + keys(tree));

        Comparator<Integer> reverse = (a, b) -> Integer.compare(b, a);
        TreeMap<Integer, String> reversed = new TreeMap<>(reverse);
        for (int n = 0; n < 8; n++) reversed.put(n, "v" + n);
        NavigableMap<Integer, String> rev = reversed.subMap(6, true, 2, false);
        System.out.println("custom-order=" + keys(rev) + ":" + (rev.comparator() == reverse)
            + ":" + rev.floorKey(1) + ":" + rev.ceilingKey(7)
            + ":" + keys(rev.subMap(5, true, 3, true)));
        System.out.println("custom-head-tail=" + keys(rev.headMap(4)) + ":" + keys(rev.tailMap(4)));
    }
}

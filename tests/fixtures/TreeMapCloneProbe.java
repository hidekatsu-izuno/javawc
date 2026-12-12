import java.util.*;

public class TreeMapCloneProbe {
    static final class Descending implements Comparator<Integer> {
        int comparisons;
        public int compare(Integer a, Integer b) {
            comparisons++;
            return b.compareTo(a);
        }
    }

    static final class TaggedMap extends TreeMap<Integer, Object> {
        final Object tag = new Object();
        TaggedMap(Comparator<Integer> order) { super(order); }
    }

    public static void main(String[] args) {
        Descending order = new Descending();
        TaggedMap map = new TaggedMap(order);
        Object shared = new Object();
        map.put(2, shared);
        map.put(1, null);
        map.put(3, "three");
        NavigableMap<Integer, Object> descending = map.descendingMap();
        Set<Integer> keys = map.keySet();
        Collection<Object> values = map.values();
        Set<Map.Entry<Integer, Object>> entries = map.entrySet();
        Iterator<Integer> before = keys.iterator();

        order.comparisons = 0;
        TaggedMap copy = (TaggedMap) map.clone();
        System.out.println(order.comparisons);
        System.out.println(copy != map && copy.tag == map.tag && copy.comparator() == order);
        System.out.println(copy.descendingMap() != descending);
        System.out.println(copy.keySet() != keys && copy.entrySet() != entries && copy.values() != values);
        System.out.println(copy.get(2) == shared && copy.containsKey(1));
        System.out.println(copy.keySet());
        copy.entrySet().iterator().next().setValue("changed");
        copy.descendingMap().remove(1);
        copy.put(4, "four");
        System.out.println(before.next());
        System.out.println(map.get(3));
        System.out.println(keys + "/" + copy.keySet());
        map.clear();
        System.out.println(copy.size() + "/" + copy.get(3));
        System.out.println(((TreeMap<?, ?>) new TreeMap<>().clone()).isEmpty());
    }
}

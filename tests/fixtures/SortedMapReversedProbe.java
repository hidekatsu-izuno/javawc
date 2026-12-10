import java.lang.reflect.Method;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.Map;
import java.util.NavigableMap;
import java.util.SequencedMap;
import java.util.SortedMap;
import java.util.TreeMap;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class SortedMapReversedProbe {
    public static void main(String[] args) {
        TreeMap<Integer, String> backing = new TreeMap<>();
        backing.put(1, "one");
        backing.put(3, "same");
        backing.put(5, "five");
        backing.put(7, "same");
        backing.put(9, "nine");
        SortedMap<Integer, String> base = Collections.checkedSortedMap(backing, Integer.class, String.class);
        SortedMap<Integer, String> view = base.reversed();
        System.out.println("shape " + view.getClass().getName() + " " + (view instanceof NavigableMap)
                + " " + (view.reversed() == base));
        System.out.println("order " + view + " " + view.comparator().compare(1, 9) + " "
                + view.firstKey() + " " + view.lastKey() + " " + view.firstEntry() + " " + view.lastEntry());
        System.out.println("projections " + view.keySet() + " " + view.values() + " "
                + ((SequencedMap<Integer, String>) base).reversed().sequencedKeySet());
        System.out.println("equal " + view.equals(base) + " " + base.equals(view)
                + " " + (base.hashCode() == view.hashCode()));
        outcome("position", () -> view.putFirst(11, "eleven"));

        Map.Entry<Integer, String> entry = view.entrySet().iterator().next();
        outcome("entry type", () -> ((Map.Entry) entry).setValue(5));
        System.out.println("entry snapshot " + entry.getClass().getName() + " "
                + entry.setValue("changed") + " " + entry.getValue() + " " + backing.get(9));
        boolean removed = view.values().remove("same");
        System.out.println("value removal " + removed + " " + view.containsKey(3) + " " + view.containsKey(7));
        view.put(3, null);
        SortedMap<Integer, String> range = view.subMap(9, 1);
        System.out.println("range " + range + " " + range.firstKey() + " " + range.lastKey()
                + " " + range.headMap(5) + " " + range.tailMap(7));
        System.out.println("range reads " + range.get(9) + " " + range.containsKey(1) + " "
                + range.containsValue(null) + " " + range.remove(1) + " " + range.size());
        System.out.println("range projections " + (range.keySet() == range.keySet()) + " "
                + (range.values() == range.values()) + " " + range.values() + " "
                + range.entrySet().contains(new AbstractMap.SimpleImmutableEntry<>(7, "same")));
        outcome("range endpoint", () -> range.tailMap(1));
        outcome("range insertion", () -> range.put(1, "outside"));
        outcome("range order", () -> view.subMap(1, 7));
        System.out.println("range identity " + (range.reversed().reversed() == range));

        Iterator<Integer> cursor = range.keySet().iterator();
        outcome("remove before next", cursor::remove);
        System.out.println("prefetch " + cursor.next() + " " + cursor.hasNext());
        cursor.remove();
        outcome("repeat bounded removal", cursor::remove);
        System.out.println("after remove " + cursor.next() + " " + backing);
        range.clear();
        System.out.println("clear range " + backing + " " + range.isEmpty());
        outcome("empty range first", range::firstKey);
        outcome("empty range last", range::lastKey);
        System.out.println("poll view " + view.pollFirstEntry() + " " + backing);
        backing.put(2, "two");
        Iterator<Integer> keys = view.keySet().iterator();
        keys.next();
        keys.remove();
        outcome("repeat full-view removal", keys::remove);

        bridges(SortedMap.class);
        bridges(view.getClass());
    }

    static void bridges(Class<?> owner) {
        ArrayList<String> methods = new ArrayList<>();
        for (Method method : owner.getDeclaredMethods()) {
            if (method.getName().equals("reversed"))
                methods.add(method.getReturnType().getSimpleName() + ":" + method.isBridge()
                        + ":" + method.isSynthetic());
        }
        Collections.sort(methods);
        System.out.println("bridges " + methods);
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

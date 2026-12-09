import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.Map;
import java.util.Set;

public class EmptyCollectionsProbe {
    static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName() + " " + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        Map<String, String> map = Collections.emptyMap();
        Set<String> set = Collections.emptySet();
        List<String> list = Collections.emptyList();
        System.out.println(map == Collections.EMPTY_MAP && set == Collections.EMPTY_SET && list == Collections.EMPTY_LIST);
        System.out.println(map == Collections.<String, String>emptyMap());
        System.out.println(map.keySet() == set && map.values() == set && (Object) map.entrySet() == set);
        System.out.println(map.getClass().getName() + " " + set.getClass().getName() + " " + list.getClass().getName());
        System.out.println(map.toString() + " " + set.toString() + " " + list.toString());
        System.out.println(map.equals(new HashMap<>()) + " " + list.equals(new ArrayList<>()));
        System.out.println(map.hashCode() + " " + set.hashCode() + " " + list.hashCode());
        System.out.println(map.isEmpty() + " " + set.isEmpty() + " " + list.isEmpty());

        System.out.println(map.get(null));
        System.out.println(map.getOrDefault(null, "fallback"));
        System.out.println(map.remove(null));
        System.out.println(map.containsKey(null) + " " + map.containsValue(null));
        map.clear();
        map.putAll(new HashMap<>());
        map.forEach((key, value) -> { throw new AssertionError(); });
        map.replaceAll((key, value) -> { throw new AssertionError(); });
        failure(() -> map.forEach(null));
        failure(() -> map.put("one", "value"));
        failure(() -> map.remove("absent", null));
        failure(() -> map.merge("absent", "value", (x, y) -> y));
        Map<String, String> one = new HashMap<>();
        one.put("one", "value");
        failure(() -> map.putAll(one));

        Collection<String> values = map.values();
        System.out.println(values.remove(null));
        values.clear();
        System.out.println(values.removeIf(item -> true));
        failure(() -> values.removeIf(null));
        System.out.println(values.containsAll(set) + " " + values.containsAll(Arrays.asList("a")));
        System.out.println(values.removeAll(set) + " " + list.retainAll(set));
        failure(() -> values.addAll(Arrays.asList("a")));
        failure(() -> list.get(-42));
        failure(() -> list.addAll(1, set));
        System.out.println(list.indexOf(null) + " " + list.lastIndexOf(null));
        list.replaceAll(item -> { throw new AssertionError(); });
        list.sort(null);

        String[] target = { "erase", "keep" };
        System.out.println(values.toArray(target) == target && target[0] == null && target[1].equals("keep"));
        System.out.println(values.toArray(new String[0]).getClass().getName());

        Iterator<String> iterator = Collections.emptyIterator();
        System.out.println(iterator == list.iterator() && iterator == set.iterator() && !iterator.hasNext());
        failure(() -> iterator.remove());
        failure(() -> iterator.next());
        failure(() -> iterator.forEachRemaining(null));
        ListIterator<String> cursor = list.listIterator(0);
        System.out.println(cursor == Collections.<String>emptyListIterator());
        System.out.println(cursor.nextIndex() + " " + cursor.previousIndex());
        failure(() -> cursor.previous());
        failure(() -> cursor.set("x"));
        failure(() -> cursor.add("x"));
        Enumeration<String> names = Collections.emptyEnumeration();
        System.out.println(!names.hasMoreElements() && names == Collections.<String>emptyEnumeration());
        failure(() -> names.nextElement());

        String[] shared = { "b", "A", "a" };
        List<String> ordered = Arrays.asList(shared);
        ordered.sort((left, right) -> 0);
        ordered.sort(null);
        ordered.replaceAll(s -> s + "!");
        for (String item : shared) System.out.println(item);
        List<String> mutable = new ArrayList<>(ordered);
        System.out.println(mutable.removeIf(s -> s.equals("A!")));
        System.out.println(mutable.size());
    }
}

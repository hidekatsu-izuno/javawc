import java.util.*;

public final class MapTraversalProbe {
    enum Key { FIRST, SECOND, THIRD }
    enum Other { FOURTH }

    static class Direct extends HashMap<Integer, String> {
        public Set<Map.Entry<Integer,String>> entrySet() { throw new AssertionError("entrySet"); }
    }

    static class Slots extends EnumMap<Key, String> {
        Slots() { super(Key.class); }
        public Set<Map.Entry<Key,String>> entrySet() { throw new AssertionError("entrySet"); }
        public String get(Object k) { throw new AssertionError("get"); }
    }

    static void attempt(Runnable body) {
        try {
            body.run();
            System.out.println("ok");
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getName());
        }
    }

    static void visit(Map<Integer,String> m) {
        attempt(() -> m.forEach(null));
        attempt(() -> m.replaceAll(null));
        m.put(2, "two");
        m.put(1, "one");
        m.put(17, null);
        m.put(null, "null");
        m.forEach((k,v) -> System.out.println(k + "/" + v));
        m.replaceAll((k,v) -> k == null ? null : k + "=" + v);
        System.out.println(m.get(17) + "/" + m.get(null) + "/" + m.containsValue(null));
        attempt(() -> m.forEach((k,v) -> {
            System.out.println("visit " + k);
            if (k != null && k == 1) m.put(4, "four");
        }));
        attempt(() -> m.replaceAll((k,v) -> {
            System.out.println("replace " + k);
            if (k != null && k == 1) m.remove(4);
            return v + "!";
        }));
        attempt(() -> m.forEach((k,v) -> { throw new IllegalStateException(); }));
        m.forEach((k,v) -> System.out.println(k + "/" + v));
        m.clear();
        System.out.println(m.size() + "/" + m.containsValue(null));
    }

    static void enumValues() {
        Slots first = new Slots();
        Slots second = new Slots();
        EnumMap<Other, String> other = new EnumMap<>(Other.class);
        System.out.println(first.equals(other) + "/" + first.equals(null) + "/" + first.hashCode());
        first.put(Key.SECOND, null);
        second.put(Key.THIRD, null);
        System.out.println(first.equals(second) + "/" + (first.hashCode() == Key.SECOND.hashCode()));
        other.put(Other.FOURTH, null);
        System.out.println(first.equals(other));
        second.clear();
        second.put(Key.SECOND, null);
        second.put(Key.FIRST, new String("value"));
        first.put(Key.FIRST, "value");
        System.out.println(first.equals(second) + "/" + (first.hashCode() == second.hashCode()));
        Map<Key,String> generic = new HashMap<>();
        generic.put(Key.FIRST, "value");
        generic.put(Key.THIRD, null);
        System.out.println(first.equals(generic));
        generic.remove(Key.THIRD);
        generic.put(Key.SECOND, null);
        System.out.println(first.equals(generic) + "/" + (first.hashCode() == generic.hashCode()));
    }

    public static void main(String[] args) {
        HashMap<Integer,String> resized = new HashMap<>(8);
        for (int key : new int[]{1,17,9,25,2,3,4}) resized.put(key, "" + key);
        System.out.println(resized.keySet());
        resized.putIfAbsent(33,"put");
        resized.computeIfAbsent(49,k -> "compute");
        resized.merge(65,"merge",(a,b) -> a + b);
        System.out.println(resized.keySet());
        resized.forEach((k,v) -> System.out.println(k + "/" + v));
        visit(new Direct());
        visit(new LinkedHashMap<>());
        LinkedHashMap<Integer,String> ordered = new LinkedHashMap<>(16, 0.75f, true);
        Set<Integer> keys = ordered.keySet();
        Collection<String> values = ordered.values();
        Set<Map.Entry<Integer,String>> entries = ordered.entrySet();
        ordered.put(3,null);
        ordered.put(1,"a");
        ordered.put(2,"b");
        System.out.println(ordered.getOrDefault(3,"missing") + "/" + keys);
        System.out.println(ordered.get(1) + "/" + values);
        System.out.println(ordered.containsValue("b") + "/" + entries);
        attempt(() -> ordered.forEach((k,v) -> ordered.get(k)));
        System.out.println(keys);
        ordered.clear();
        System.out.println(keys.isEmpty() + "/" + values.isEmpty() + "/" + entries.isEmpty());
        enumValues();
    }
}

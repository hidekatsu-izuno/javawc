import java.lang.ref.WeakReference;
import java.util.AbstractMap;
import java.util.HashMap;
import java.util.Collection;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;

public final class WeakHashMapProbe {
    private static Key[] roots;

    private static final class Key {
        final int id;

        Key(int id) {
            this.id = id;
        }

        @Override public int hashCode() {
            return id % 29;
        }

        @Override public boolean equals(Object other) {
            return other instanceof Key && id == ((Key) other).id;
        }

        @Override public String toString() {
            return "key" + id;
        }
    }

    private static final class Overridden extends WeakHashMap<Key, String> {
        Overridden(Map<Key, String> source) {
            super(source);
        }

        @Override public String put(Key key, String value) {
            return super.put(key, value + "!");
        }

    }

    public static void main(String[] args) {
        exerciseViewsAndResizing();
        exerciseCollection();
        exerciseIteratorPinning();
        exerciseSnapshotsAndCallbacks();
        expect(() -> new WeakHashMap<>(-1));
        expect(() -> new WeakHashMap<>(8, Float.NaN));
        expect(() -> new WeakHashMap<>(8, 0.0f));
        expect(() -> new WeakHashMap<>((Map<?, ?>) null));
    }

    private static void exerciseViewsAndResizing() {
        WeakHashMap<Key, String> map = new WeakHashMap<>(1, 0.5f);
        Set<Key> keys = map.keySet();
        Collection<String> values = map.values();
        Set<Map.Entry<Key, String>> entries = map.entrySet();
        roots = new Key[320];
        for (int i = 0; i < roots.length; i++) {
            roots[i] = new Key(i);
            map.put(roots[i], "value" + i);
        }
        System.gc();
        int count = 0;
        for (int i = 0; i < roots.length; i++) {
            if (("value" + i).equals(map.get(new Key(i)))) count++;
        }
        System.out.println(count + " " + map.size() + " " + keys.size() + " " + values.size() + " " + entries.size());
        System.out.println(map.put(null, null) + " " + map.containsKey(null) + " " + map.containsValue(null));
        System.out.println(map.getOrDefault(null, "fallback") + " " + map.putIfAbsent(null, "null key"));
        System.out.println(map.get(null) + " " + map.put(new Key(10), "updated") + " " + map.get(roots[10]));
        System.out.println(map.computeIfAbsent(roots[10], key -> "unused") + " " + map.compute(roots[10], (key, old) -> old + "!"));
        System.out.println(keys.contains(new Key(11)) + " " + values.remove("value11") + " " + keys.contains(roots[11]));

        Map.Entry<Key, String> entry = entries.iterator().next();
        System.out.println(entry.equals(entry) + " " + entries.contains(entry) + " " + (entry.hashCode() == entryHash(entry)));
        System.out.println(entry.setValue("replacement").equals("replacement") + " " + map.get(entry.getKey()));
        System.out.println(entries.remove(entry) + " " + entries.contains(entry));

        Iterator<Key> cursor = keys.iterator();
        Key returned = cursor.next();
        cursor.remove();
        System.out.println(map.containsKey(returned) + " " + cursor.hasNext());
        expect(() -> cursor.remove());
        map.put(roots[11], "restored");
        expect(() -> cursor.next());

        WeakHashMap<Key, String> copy = new WeakHashMap<>(map);
        System.out.println(copy.size() + " " + copy.equals(map) + " " + (copy.hashCode() == map.hashCode()));
        map.clear();
        System.out.println(keys.isEmpty() + " " + values.isEmpty() + " " + entries.iterator().hasNext());
        map.putAll(copy);
        System.out.println(map.equals(copy) + " " + (keys == map.keySet()));
        roots = null;
    }

    private static int entryHash(Map.Entry<?, ?> entry) {
        Object key = entry.getKey();
        Object value = entry.getValue();
        return (key == null ? 0 : key.hashCode()) ^ (value == null ? 0 : value.hashCode());
    }

    private static void exerciseCollection() {
        WeakHashMap<Key, Object> map = new WeakHashMap<>();
        map.put(null, "permanent");
        WeakReference<?> value = ephemeral(map);
        Iterator<Key> cursor = map.keySet().iterator();
        long deadline = System.nanoTime() + 2_000_000_000L;
        while (map.size() != 1 && System.nanoTime() < deadline) {
            System.gc();
            long pollUntil = System.nanoTime() + 2_000_000L;
            while (map.size() != 1 && System.nanoTime() < pollUntil) {
                // The reference handler may enqueue the collected key after System.gc returns.
            }
        }
        System.out.println(map.size() + " " + !map.containsKey(new Key(1000)) + " " + map.get(null));
        System.out.println(cursor.next() == null && !cursor.hasNext());
        for (int pass = 0; pass < 100 && value.get() != null; pass++) System.gc();
        System.out.println(value.get() == null);

        WeakReference<?> self = selfValue(map);
        System.gc();
        System.out.println(self.get() != null && map.size() == 2);
        map.clear();
        System.out.println(map.isEmpty());
    }

    private static WeakReference<Object> ephemeral(WeakHashMap<Key, Object> map) {
        Key key = new Key(1000);
        Object value = new Object();
        map.put(key, value);
        return new WeakReference<>(value);
    }

    private static WeakReference<Key> selfValue(WeakHashMap<Key, Object> map) {
        Key key = new Key(1001);
        map.put(key, key);
        return new WeakReference<>(key);
    }

    private static void exerciseIteratorPinning() {
        WeakHashMap<Key, Object> map = new WeakHashMap<>();
        roots = new Key[] {new Key(1010)};
        map.put(roots[0], "pinned");
        Iterator<Map.Entry<Key, Object>> cursor = map.entrySet().iterator();
        System.out.println(cursor.hasNext());
        roots = null;
        System.gc();
        Map.Entry<Key, Object> entry = cursor.next();
        System.gc();
        System.out.println(entry.getKey().id + " " + entry.getValue() + " " + entry);
        cursor.remove();
        System.out.println(map.isEmpty());
    }

    private static void exerciseSnapshotsAndCallbacks() {
        roots = new Key[] {new Key(7)};
        WeakHashMap<Key, String> map = new WeakHashMap<>();
        map.put(roots[0], "before");
        Key[] keys = map.keySet().toArray(new Key[0]);
        String[] values = {"old", "old", "old"};
        System.out.println((keys[0] == roots[0]) + " " + (map.values().toArray(values) == values)
            + " " + values[0] + " " + values[1] + " " + values[2]);
        Object[] copies = map.entrySet().toArray();
        @SuppressWarnings("unchecked")
        Map.Entry<Key, String> copy = (Map.Entry<Key, String>) copies[0];
        System.out.println(copy.getClass().getName() + " " + copy.setValue("after") + " " + map.get(roots[0]));
        AbstractMap.SimpleImmutableEntry<Key, String> immutable = new AbstractMap.SimpleImmutableEntry<>(copy);
        System.out.println(immutable.equals(copy) + " " + immutable);
        expect(() -> immutable.setValue("ignored"));
        map.replaceAll((key, value) -> value + "!");
        map.forEach((key, value) -> System.out.println(key + " " + value));
        expect(() -> map.forEach((key, value) -> map.clear()));

        Map<Key, String> source = new HashMap<>();
        source.put(roots[0], "copy");
        Overridden overridden = new Overridden(source);
        System.out.println(overridden.get(roots[0]));
        source.put(roots[0], "bulk");
        overridden.putAll(source);
        System.out.println(overridden.get(roots[0]));
        roots = null;
    }

    private static void expect(Runnable action) {
        try {
            action.run();
            System.out.println("missing exception");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName()
                + (expected instanceof NullPointerException ? "" : " " + expected.getMessage()));
        }
    }
}

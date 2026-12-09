import java.util.Arrays;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;

public final class ConcurrentHashMapProbe {
    static final class Key {
        final int value;

        Key(int value) { this.value = value; }

        @Override public int hashCode() { return value % 5; }

        @Override public boolean equals(Object other) {
            return other instanceof Key && ((Key) other).value == value;
        }
    }

    public static void main(String[] args) {
        ConcurrentHashMap<Key, String> map = new ConcurrentHashMap<>(2, 0.75f, 1);
        ConcurrentMap<Key, String> concurrent = map;
        Map<Key, String> generic = concurrent;
        Key first = new Key(1);
        Key second = new Key(2);
        System.out.println(map.getClass().getName());
        System.out.println(map instanceof ConcurrentMap && !HashMap.class.isInstance(map));
        System.out.println(map.isEmpty() + " " + map.mappingCount());
        System.out.println(generic.put(first, "one") + " " + concurrent.putIfAbsent(new Key(1), "ignored"));
        System.out.println(map.getOrDefault(second, "absent") + " " + map.contains("one"));
        System.out.println(concurrent.remove(first, null) + " " + concurrent.replace(first, "no", "new"));
        System.out.println(concurrent.replace(first, "one", "ONE") + " " + map.replace(first, "one"));
        System.out.println(map.computeIfAbsent(second, key -> "two"));
        System.out.println(map.computeIfAbsent(first, key -> { throw new AssertionError(); }));
        System.out.println(map.computeIfPresent(second, (key, old) -> null) + " " + map.containsKey(second));
        System.out.println(map.compute(second, (key, old) -> "again") + " " + map.merge(second, "!", String::concat));
        System.out.println(map.merge(second, "!", (old, value) -> null) + " " + map.containsKey(second));
        if (args.length == 0) {
            expect(() -> map.computeIfAbsent(second, key -> map.computeIfAbsent(key, ignored -> "recursive")));
        }
        expect(() -> map.compute(second, (key, old) -> { throw new IllegalArgumentException("callback"); }));
        System.out.println(map.put(second, "recovered") + " " + map.get(second));
        expect(() -> map.get(null));
        expect(() -> map.put(first, null));
        expect(() -> map.remove(null, null));
        expect(() -> map.containsValue(null));
        expect(() -> map.merge(first, null, String::concat));
        expect(() -> new ConcurrentHashMap<>(-1));
        expect(() -> new ConcurrentHashMap<>(1, 0.0f));
        expect(() -> new ConcurrentHashMap<>(1, 0.75f, 0));

        ConcurrentHashMap<Key, String> copy = new ConcurrentHashMap<>(map);
        System.out.println(copy.equals(map) && copy.hashCode() == map.hashCode());
        copy.clear();
        copy.putAll(map);
        System.out.println(copy.equals(map));
        Set<Key> views = generic.keySet();
        System.out.println((views == map.keySet()) + " " + (map.values() == map.values()));
        expect(() -> views.add(new Key(3)));
        expect(() -> views.addAll(Collections.emptyList()));
        ConcurrentHashMap.KeySetView<Key, String> addable = map.keySet("added");
        System.out.println((addable.getMap() == map) + " " + addable.getMappedValue());
        System.out.println(addable.addAll(Arrays.asList(first, new Key(3))) + " " + addable.containsAll(views));
        System.out.println(map.get(new Key(3)));
        System.out.println(addable.equals(views) && addable.hashCode() == views.hashCode());
        Set<Integer> independent = ConcurrentHashMap.newKeySet(3);
        System.out.println(independent.add(1) + " " + independent.add(1));
        System.out.println(independent.removeAll(Arrays.asList(2, 1)) + " " + independent.isEmpty());

        Iterator<Map.Entry<Key, String>> entries = map.entrySet().iterator();
        Map.Entry<Key, String> entry = entries.next();
        Key entryKey = entry.getKey();
        String old = map.put(entryKey, "actual");
        System.out.println(old.equals(entry.setValue("write-through")) + " " + map.get(entryKey));
        entries.remove();
        expect(() -> entries.remove());
        System.out.println(map.containsKey(entryKey));
        map.replaceAll((key, value) -> value + "!");
        final int[] count = {0};
        map.forEach((key, value) -> { if (value.length() > 1) count[0]++; });
        System.out.println(count[0] == map.size());
        System.out.println(map.values().remove(null));

        ConcurrentHashMap<Key, String> changing = new ConcurrentHashMap<>(2);
        for (int i = 0; i < 10; i++) changing.put(new Key(i), "before");
        Iterator<Key> weak = changing.keySet().iterator();
        for (int i = 10; i < 80; i++) changing.put(new Key(i), "after");
        Set<Key> seen = new HashSet<>();
        boolean duplicates = false;
        try {
            while (weak.hasNext()) duplicates |= !seen.add(weak.next());
        } catch (ConcurrentModificationException ex) {
            throw new AssertionError("weak iterator failed");
        }
        boolean sawOriginal = true;
        for (int i = 0; i < 10; i++) sawOriginal &= seen.contains(new Key(i));
        System.out.println(sawOriginal + " " + duplicates + " " + changing.mappingCount());
        Enumeration<Key> keys = changing.keys();
        Enumeration<String> values = changing.elements();
        int keyCount = 0;
        int valueCount = 0;
        while (keys.hasMoreElements()) { keys.nextElement(); keyCount++; }
        while (values.hasMoreElements()) { values.nextElement(); valueCount++; }
        System.out.println(keyCount + " " + valueCount);
    }

    private static void expect(Runnable action) {
        try {
            action.run();
            throw new AssertionError("Expected failure");
        } catch (RuntimeException expected) {
            String detail = expected instanceof IllegalStateException ? " " + expected.getMessage() : "";
            System.out.println(expected.getClass().getName() + detail);
        }
    }
}

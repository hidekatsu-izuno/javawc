import java.util.Collection;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;

public final class EnumMapProbe {
    enum Key {
        FIRST { public String toString() { return "first"; } }, SECOND, THIRD, FOURTH
    }
    enum Other { FIRST }

    static final class DerivedMap extends EnumMap<Key, String> {
        final Object marker = new Object();
        DerivedMap() { super(Key.class); }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        EnumMap<Key, String> map = new EnumMap<>(Key.class);
        Map<Key, String> typed = map;
        Set<Key> keys = map.keySet();
        Collection<String> values = map.values();
        Set<Map.Entry<Key, String>> entries = map.entrySet();
        System.out.println(map.isEmpty() && keys.isEmpty());
        typed.put(Key.FOURTH, "d");
        map.put(Key.SECOND, null);
        map.put(Key.FIRST, "a");
        System.out.println(map.size() + " " + map.containsKey(Key.SECOND) + " " + map.containsValue(null));
        System.out.println(map.get(Other.FIRST) + " " + map.containsKey(null) + " " + map.remove(Other.FIRST));
        System.out.println(keys == map.keySet() && values == map.values() && entries == map.entrySet());
        System.out.println(keys.iterator().getClass().getName());
        System.out.println(values.iterator().getClass().getName());
        System.out.println(entries.iterator().getClass().getName());
        for (Key key : keys) System.out.println(key.name() + " " + map.get(key));
        for (String value : values) System.out.println(value);
        for (Map.Entry<Key, String> entry : entries) System.out.println(entry.toString());

        Iterator<Map.Entry<Key, String>> iterator = entries.iterator();
        Map.Entry<Key, String> first = iterator.next();
        System.out.println(first.setValue("new") + " " + map.get(Key.FIRST));
        System.out.println(entries.contains(first) + " " + first.equals(first));
        iterator.remove();
        System.out.println(map.containsKey(Key.FIRST) + " " + first.equals(first));
        try {
            first.getKey();
            throw new AssertionError("Expected IllegalStateException");
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        map.put(Key.THIRD, "c");
        while (iterator.hasNext()) System.out.println(iterator.next());

        EnumMap<Key, String> copy = new EnumMap<>(map);
        System.out.println(copy.equals(map) + " " + (copy.hashCode() == map.hashCode()));
        System.out.println(values.remove(null) + " " + keys.remove(Key.FOURTH));
        System.out.println(copy.size() + " " + map.size());
        map.putAll(copy);
        System.out.println(map.equals(copy));
        Map<Key, String> hash = new HashMap<>();
        hash.put(Key.THIRD, "from hash");
        EnumMap<Key, String> inferred = new EnumMap<>(hash);
        System.out.println(inferred.get(Key.THIRD));
        map.putAll(hash);
        System.out.println(map.get(Key.THIRD));
        System.out.println(entries.remove(inferred.entrySet().iterator().next()) + " " + map.containsKey(Key.THIRD));

        EnumMap wrong = new EnumMap<>(Other.class);
        map.putAll(wrong);
        wrong.put(Other.FIRST, "wrong");
        try {
            map.putAll(wrong);
            throw new AssertionError("Expected ClassCastException");
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ((EnumMap) map).put(Other.FIRST, "wrong");
            throw new AssertionError("Expected ClassCastException");
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
        values.clear();
        System.out.println(map.size() + " " + keys.iterator().hasNext());

        DerivedMap derived = new DerivedMap();
        derived.put(Key.FIRST, "original");
        derived.put(Key.SECOND, null);
        Set<Key> originalKeys = derived.keySet();
        DerivedMap cloned = (DerivedMap) derived.clone();
        System.out.println((derived != cloned) + " " + (derived.marker == cloned.marker));
        System.out.println((originalKeys != cloned.keySet()) + " " + cloned.equals(derived));
        cloned.put(Key.FIRST, "changed");
        System.out.println(derived.get(Key.FIRST) + " " + cloned.get(Key.FIRST));

        Map<Key, String> defaults = cloned;
        System.out.println(defaults.getOrDefault(Key.SECOND, "default") + " " + defaults.getOrDefault(Key.THIRD, "default"));
        System.out.println(defaults.putIfAbsent(Key.SECOND, "set") + " " + defaults.putIfAbsent(Key.SECOND, "ignored"));
        System.out.println(defaults.replace(Key.SECOND, "set", "replace") + " " + defaults.replace(Key.THIRD, "ignored"));
        System.out.println(defaults.computeIfAbsent(Key.THIRD, Key::name));
        System.out.println(defaults.computeIfPresent(Key.SECOND, (key, value) -> null) + " " + defaults.containsKey(Key.SECOND));
        System.out.println(defaults.compute(Key.SECOND, (key, value) -> key.name()));
        System.out.println(defaults.merge(Key.THIRD, "go", String::concat));
        System.out.println(defaults.remove(Key.THIRD, "wrong") + " " + defaults.remove(Key.THIRD, "THIRDgo"));
        defaults.replaceAll((key, value) -> key.name() + ":" + value);
        defaults.forEach((key, value) -> System.out.println(key.name() + " " + value));
        System.out.println(defaults);
        EnumMap<Key, Object> self = new EnumMap<>(Key.class);
        self.put(Key.FIRST, self);
        System.out.println(self);
    }
}

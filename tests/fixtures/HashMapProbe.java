import java.util.Collection;
import java.util.ConcurrentModificationException;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;

public final class HashMapProbe {
    private static final class Key {
        private final int id;

        Key(int id) { this.id = id; }

        @Override
        public int hashCode() { return id & 7; }

        @Override
        public boolean equals(Object other) {
            return other instanceof Key && id == ((Key) other).id;
        }
    }

    public static void main(String[] args) {
        Map<Key, Integer> collisions = new HashMap<>(0, 0.5f);
        for (int i = 0; i < 300; i++) {
            collisions.put(new Key(i), i);
        }
        int sum = 0;
        for (int i = 0; i < 300; i++) {
            sum += collisions.get(new Key(i));
        }
        System.out.println(sum);
        System.out.println(collisions.put(new Key(20), -20));
        System.out.println(collisions.remove(new Key(20)));
        System.out.println(collisions.size());

        Map<String, String> map = new HashMap<>();
        Set<String> keys = map.keySet();
        Collection<String> values = map.values();
        Set<Map.Entry<String, String>> entries = map.entrySet();
        System.out.println(keys == map.keySet());
        System.out.println(values == map.values());
        System.out.println(entries == map.entrySet());
        map.put(null, null);
        System.out.println(map.containsKey(null));
        System.out.println(map.containsValue(null));
        System.out.println(map.getOrDefault(null, "default"));
        System.out.println(map.getOrDefault("absent", "default"));
        System.out.println(map.putIfAbsent(null, "refill"));
        System.out.println(map.putIfAbsent(null, "keep"));
        System.out.println(map.replace(null, "refill", "updated"));
        System.out.println(map.remove(null, "wrong"));
        System.out.println(values.remove("updated"));
        System.out.println(keys.isEmpty());

        map.put(new String("one"), "first");
        map.put(new String("two"), "second");
        Iterator<Map.Entry<String, String>> iterator = entries.iterator();
        try {
            iterator.remove();
        } catch (IllegalStateException expected) {
            System.out.println("remove before next");
        }
        Map.Entry<String, String> entry = iterator.next();
        String key = entry.getKey();
        System.out.println(entry.getValue().equals(map.get(key)));
        entry.setValue("changed");
        System.out.println(map.get(key));
        iterator.remove();
        System.out.println(keys.contains(key));
        System.out.println(entries.size());
        iterator.next();
        map.put("new", null);
        try {
            iterator.next();
        } catch (ConcurrentModificationException expected) {
            System.out.println("structural change detected");
        }
        Map<String, String> copy = new HashMap<>(map);
        System.out.println(copy.equals(map));
        System.out.println(copy.hashCode() == map.hashCode());
        System.out.println(entries.contains(copy.entrySet().iterator().next()));
        copy.clear();
        System.out.println(copy.size());
        System.out.println(map.size());

        Map<String, String> calculated = new HashMap<>();
        calculated.put("empty", null);
        System.out.println(calculated.computeIfAbsent("empty", keyName -> null));
        System.out.println(calculated.containsKey("empty"));
        System.out.println(calculated.computeIfAbsent("empty", keyName -> keyName + "!"));
        System.out.println(calculated.computeIfAbsent("empty", keyName -> "unchanged"));
        System.out.println(calculated.computeIfPresent("empty", (keyName, value) -> value + "?"));
        System.out.println(calculated.compute("empty", (keyName, value) -> null));
        System.out.println(calculated.containsKey("empty"));
        System.out.println(calculated.merge("empty", "left", (left, right) -> "unexpected"));
        System.out.println(calculated.merge("empty", "right", (left, right) -> left + right));
        if (!System.getProperty("java.specification.version").equals("1.8")) {
            try {
                calculated.compute("recursive", (keyName, value) -> {
                    calculated.put("side", "effect");
                    return "unused";
                });
            } catch (ConcurrentModificationException expected) {
                System.out.println(calculated.containsKey("side") && !calculated.containsKey("recursive"));
            }
        }
        String[] split = "first.second".split("\\.");
        System.out.println(split[0] + ":" + split[1]);

        Map<Object, String> identity = new HashMap<>();
        Object plain = new Object();
        int hash = System.identityHashCode(plain);
        identity.put(plain, "identity");
        Object array = new int[1];
        identity.put(array, "array");
        identity.put(new int[1], "other array");
        System.out.println(hash == plain.hashCode() && hash == System.identityHashCode(plain));
        System.out.println(System.identityHashCode(null));
        System.out.println(identity.get(plain));
        System.out.println(identity.get(array));
        System.out.println(identity.size());
        System.out.println(Integer.valueOf(-3).hashCode());
        System.out.println(Double.valueOf(1.0d).hashCode());
        System.out.println(Double.valueOf(Double.NaN).hashCode());
        System.out.println(Double.valueOf(-0.0d).hashCode());

        try {
            new HashMap<>(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("negative capacity");
        }
        try {
            new HashMap<>(2, Float.NaN);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid load factor");
        }
    }
}

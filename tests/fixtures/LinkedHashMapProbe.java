import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

public class LinkedHashMapProbe {
    static final class Cache extends LinkedHashMap<String, String> {
        Cache() { super(2, 0.75f, true); }
        protected boolean removeEldestEntry(Map.Entry<String, String> eldest) {
            System.out.println("eldest:" + eldest.getKey());
            return size() > 3;
        }
    }

    static void dump(Map<String, String> map) {
        for (Map.Entry<String, String> entry : map.entrySet()) {
            System.out.print(entry.getKey() + "=" + entry.getValue() + " ");
        }
        System.out.println();
    }

    public static void main(String[] args) {
        Map<String, String> order = new LinkedHashMap<>(1);
        order.put("Aa", "a");
        order.put(null, null);
        order.put("BB", "b");
        order.put("Aa", "A");
        order.put("next", "N");
        order.get("Aa");
        dump(order);
        order.remove("BB");
        order.put("BB", "B");
        dump(new LinkedHashMap<>(order));
        Iterator<String> keys = order.keySet().iterator();
        System.out.println(keys.next());
        keys.remove();
        System.out.println(keys.next());
        dump(order);

        LinkedHashMap<String, String> access = new LinkedHashMap<>(8, 1.0f, true);
        access.put("x", "X");
        access.put("y", "Y");
        access.put("z", null);
        access.getOrDefault("x", "absent");
        access.getOrDefault("z", "absent");
        access.containsKey("y");
        access.values().contains("X");
        dump(access);
        access.putIfAbsent("x", "irrelevant");
        access.replace("y", "wrong", "irrelevant");
        access.computeIfAbsent("z", k -> "Z");
        access.merge("y", "*", (a, b) -> a + b);
        access.computeIfPresent("x", (k, v) -> v);
        dump(access);
        Iterator<Map.Entry<String, String>> cursor = access.entrySet().iterator();
        cursor.next().setValue("ok");
        System.out.println(cursor.next().getKey());
        access.get("z");
        try {
            cursor.next();
        } catch (ConcurrentModificationException expected) {
            System.out.println("modified");
        }
        access.clear();
        access.put("fresh", "new");
        dump(access);

        Cache cache = new Cache();
        cache.put("1", "one");
        cache.put("2", "two");
        cache.put("3", "three");
        cache.get("1");
        cache.computeIfAbsent("4", k -> "four");
        cache.merge("5", "five", (a, b) -> a + b);
        dump(cache);
    }
}

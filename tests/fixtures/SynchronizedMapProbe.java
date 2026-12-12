import java.util.*;

public class SynchronizedMapProbe {
    static String locked(Map<?, ?> view, String value) {
        if (!Thread.holdsLock(view)) throw new AssertionError("unlocked " + value);
        return value;
    }

    public static void main(String[] args) throws InterruptedException {
        Map<String, String> base = new LinkedHashMap<>();
        Map<String, String> map = Collections.synchronizedMap(base);
        Set<String> keys = map.keySet();
        Collection<String> values = map.values();
        Set<Map.Entry<String, String>> entries = map.entrySet();
        System.out.println(map.getClass().getName() + " " + map.isEmpty());
        System.out.println((keys == map.keySet()) + " " + (values == map.values()) + " " + (entries == map.entrySet()));
        System.out.println(map.put("a", "x") + " " + map.putIfAbsent("a", "y"));
        map.putAll(Collections.singletonMap("b", "z"));
        System.out.println(map.replace("a", "x", "1") + " " + map.replace("b", "2"));
        System.out.println(map.get("a") + " " + map.getOrDefault("none", "-") + " " + map.size());
        System.out.println(map.computeIfAbsent("c", k -> locked(map, "3")));
        System.out.println(map.computeIfPresent("c", (k, v) -> locked(map, v + "!")));
        System.out.println(map.compute("a", (k, v) -> locked(map, v + k)));
        System.out.println(map.merge("b", "+", (a, b) -> locked(map, a + b)));
        map.replaceAll((k, v) -> locked(map, v + "."));
        map.forEach((k, v) -> System.out.println(locked(map, k + "=" + v)));
        keys.forEach(k -> System.out.println(locked(map, k) + " " + Thread.holdsLock(keys)));
        values.forEach(v -> System.out.println(locked(map, v)));
        entries.forEach(e -> System.out.println(locked(map, e.getKey())));
        System.out.println(map.equals(base) + " " + (map.hashCode() == base.hashCode()) + " " + map);
        System.out.println(map.containsKey("a") + " " + map.containsValue("1a."));
        try {
            map.compute("a", (k, v) -> { throw new IllegalStateException(locked(map, "failure")); });
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage() + " released=" + !Thread.holdsLock(map));
        }
        Thread worker = new Thread(() -> keys.remove("a"));
        synchronized (map) {
            worker.start();
            long deadline = System.nanoTime() + 5000000000L;
            while (worker.getState() != Thread.State.BLOCKED && worker.isAlive()
                    && System.nanoTime() < deadline) Thread.yield();
            System.out.println("blocked " + (worker.getState() == Thread.State.BLOCKED) + " " + base.size());
        }
        worker.join();
        System.out.println(values.remove("2+.") + " " + base);
        entries.iterator().next().setValue("updated");
        System.out.println(map.remove("c", "bad") + " " + map.remove("c"));
        base.put("after", "value");
        System.out.println(keys + " " + entries);
        map.clear();
        System.out.println(base.isEmpty());
        try {
            Collections.synchronizedMap(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}

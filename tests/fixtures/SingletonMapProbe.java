import java.io.Serializable;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

public class SingletonMapProbe {
    public static void main(String[] args) {
        Map<String, Integer> map = Collections.singletonMap(null, null);
        Map<String, Integer> expected = new HashMap<>();
        expected.put(null, null);
        System.out.println(map + " " + map.size() + " " + map.isEmpty() + " "
                + map.getOrDefault(null, 7) + " " + map.getOrDefault("absent", 7)
                + " " + map.containsKey(null) + " " + map.containsValue(null)
                + " " + map.equals(expected) + " " + map.hashCode());
        System.out.println("views " + map.keySet().contains(null) + " "
                + map.values().contains(null) + " " + map.entrySet().iterator().next()
                + " " + (map instanceof Serializable)
                + " " + (map.keySet() == map.keySet())
                + " " + (map.entrySet() == map.entrySet()));
        System.out.println("absent removal " + map.remove("absent"));
        Map<String, Integer> nonNull = Collections.singletonMap("key", 7);
        System.out.println("non-null hash " + nonNull.hashCode() + " "
                + (nonNull.hashCode() == ("key".hashCode() ^ Integer.hashCode(7))));
        map.putAll(Collections.emptyMap());
        map.forEach((key, value) -> System.out.println("visit " + key + " " + value));
        reject(() -> map.remove(null));
        reject(() -> map.computeIfAbsent(null, key -> 42));
        reject(() -> map.entrySet().iterator().next().setValue(3));
        reject(map::clear);
    }

    private static void reject(Runnable action) {
        try {
            action.run();
            System.out.println("accepted");
        } catch (UnsupportedOperationException failure) {
            System.out.println("rejected");
        }
    }
}

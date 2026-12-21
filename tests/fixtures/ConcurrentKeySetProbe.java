import java.util.*;
import java.util.concurrent.ConcurrentHashMap;

public class ConcurrentKeySetProbe {
    public static void main(String[] args) {
        ConcurrentHashMap<String, Integer> map = new ConcurrentHashMap<>();
        map.put("a", 1);
        System.out.println(map + " " + map.hashCode() + " " + map.equals(Map.of("a", 1)));
        ConcurrentHashMap.KeySetView<String, Integer> keys = map.keySet();
        map.put("b", 2);
        TreeSet<String> seen = new TreeSet<>();
        keys.forEach(seen::add);
        Spliterator<String> split = keys.spliterator();
        System.out.println(seen + " " + split.characteristics() + " " + split.estimateSize());
        seen.clear();
        split.forEachRemaining(seen::add);
        System.out.println(seen + " " + map.equals(Map.of("a", 1)));
    }
}

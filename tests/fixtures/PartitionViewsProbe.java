import java.util.Collections;
import java.util.Iterator;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.stream.Stream;
import static java.util.stream.Collectors.*;

public class PartitionViewsProbe {
    static void rejects(Runnable action) {
        try {
            action.run();
            throw new AssertionError("accepted mutation");
        } catch (UnsupportedOperationException expected) {
            System.out.println("fixed");
        }
    }

    public static void main(String[] args) {
        Map<Boolean, Long> counts = Stream.of("a", "b", "cd").collect(partitioningBy(s -> s.length() == 1, counting()));
        System.out.println(counts.getClass().getName() + "/" + counts.getClass().getSuperclass().getName());
        System.out.println(counts.get(null) + "/" + counts.containsKey(null) + "/" + counts.containsValue(null));
        System.out.println(counts.getOrDefault("other", 99L) + "/" + counts.containsKey("other"));
        System.out.println(counts.remove(null) + "/" + counts.remove(1) + "/" + counts.remove(true, 9L));
        counts.putAll(Collections.emptyMap());
        System.out.println(counts.putIfAbsent(false, 8L) + "/" + counts.computeIfAbsent(true, k -> 8L));
        System.out.println(counts.keySet() + "/" + counts.values() + "/" + counts.entrySet());
        System.out.println((counts.keySet() == counts.keySet()) + "/" + (counts.values() == counts.values())
            + "/" + (counts.entrySet() == counts.entrySet()));
        System.out.println(counts.keySet().remove("bad") + "/" + counts.values().remove(8L) + "/" + counts.entrySet().remove(null));
        Iterator<Map.Entry<Boolean, Long>> it = counts.entrySet().iterator();
        Map.Entry<Boolean, Long> entry = it.next();
        System.out.println(entry.getClass().getName() + "/" + entry + "/" + it.next() + "/" + it.hasNext());
        try {
            it.next();
            throw new AssertionError("iterator overflow");
        } catch (NoSuchElementException expected) {
            System.out.println("end");
        }
        rejects(() -> it.remove());
        rejects(() -> entry.setValue(7L));
        rejects(() -> counts.remove(false));
        rejects(() -> counts.keySet().remove(true));
        rejects(() -> counts.values().remove(2L));
        rejects(() -> counts.entrySet().remove(entry));
        rejects(() -> counts.clear());
        rejects(() -> counts.replace(true, 9L));
        System.out.println(counts);
        Map<Boolean, Long> same = Stream.of("x", "y", "zz").collect(partitioningBy(s -> s.length() == 1, counting()));
        System.out.println(counts.equals(same) + "/" + (counts.hashCode() == same.hashCode()));
        Map<Boolean, String> nullable = Stream.of(1).collect(partitioningBy(x -> x > 0, collectingAndThen(counting(), n -> n == 0L ? null : "x")));
        System.out.println(nullable.containsKey(false) + "/" + nullable.getOrDefault(false, "unknown") + "/" + nullable.containsValue(null));
    }
}

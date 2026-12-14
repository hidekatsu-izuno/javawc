import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.BiFunction;
import java.util.function.Consumer;

public class ConcurrentMapBulkProbe {
    private static final long ONE_TASK = Long.MAX_VALUE;
    private static int total;

    private static void nullCheck(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        ConcurrentHashMap<Integer, Integer> map = new ConcurrentHashMap<>();
        System.out.println(map.reduceKeys(ONE_TASK, Integer::sum));
        System.out.println(map.searchValues(ONE_TASK, n -> n) == null);
        System.out.println(map.reduceToLong(ONE_TASK, (k, v) -> k + v, 12345678901L, Long::sum));
        nullCheck(() -> map.forEachKey(ONE_TASK, (Consumer<Integer>) null));
        nullCheck(() -> map.forEach(ONE_TASK, (BiFunction<Integer, Integer, Integer>) null, x -> {}));
        nullCheck(() -> map.searchEntries(ONE_TASK, null));
        nullCheck(() -> map.reduceValues(ONE_TASK, x -> x, null));
        nullCheck(() -> map.reduceKeysToDouble(ONE_TASK, x -> x, 0, null));

        for (int i = 1; i <= 40; i++) map.put(i, i * 2);
        map.forEach(ONE_TASK, (k, v) -> total += k + v);
        map.forEach(ONE_TASK, (k, v) -> k % 2 == 0 ? v : null, x -> total += x);
        map.forEachKey(ONE_TASK, k -> total += k);
        map.forEachValue(ONE_TASK, v -> total += v);
        map.forEachEntry(ONE_TASK, e -> total += e.getKey() + e.getValue());
        map.forEachKey(ONE_TASK, k -> k > 20 ? k : null, x -> total += x);
        map.forEachValue(ONE_TASK, v -> v > 20 ? v : null, x -> total += x);
        map.forEachEntry(ONE_TASK, e -> e.getValue() > 50 ? e.getKey() : null, x -> total += x);
        System.out.println(total);
        Integer found = map.search(ONE_TASK, (k, v) -> k == 12 ? v : null);
        Integer key = map.searchKeys(ONE_TASK, k -> k == 14 ? k : null);
        Integer value = map.searchValues(ONE_TASK, v -> v == 42 ? v : null);
        Map.Entry<Integer, Integer> entry = map.searchEntries(ONE_TASK, e -> e.getKey() == 6 ? e : null);
        System.out.println(found + "/" + key + "/" + value + "/" + entry);
        System.out.println(entry.getClass().getName());
        try {
            entry.setValue(-1);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable entry");
        }
        map.put(6, 120);
        System.out.println(entry.getValue());
        System.out.println(map.reduce(ONE_TASK, (k, v) -> v > 20 ? k : null, Integer::sum).intValue());
        System.out.println(map.reduceKeys(ONE_TASK, Integer::sum));
        System.out.println(map.reduceValues(ONE_TASK, Integer::sum));
        System.out.println(map.reduceEntries(ONE_TASK, (a, b) -> a.getKey() > b.getKey() ? a : b));
        System.out.println(map.reduceKeys(ONE_TASK, k -> k > 10 ? k : null, Integer::sum).intValue());
        System.out.println(map.reduceValues(ONE_TASK, v -> v > 20 ? v : null, Integer::sum).intValue());
        System.out.println(map.reduceEntries(ONE_TASK, e -> e.getKey() * e.getValue(), Integer::sum).intValue());
        System.out.println(map.reduce(ONE_TASK, (k, v) -> null, Integer::sum) == null);
        System.out.println(map.reduceToInt(ONE_TASK, (k, v) -> k + v, 11, Integer::sum));
        System.out.println(map.reduceKeysToInt(ONE_TASK, k -> k, 11, Integer::sum));
        System.out.println(map.reduceValuesToInt(ONE_TASK, v -> v, 11, Integer::sum));
        System.out.println(map.reduceEntriesToInt(ONE_TASK, e -> e.getValue(), 11, Integer::sum));
        System.out.println(map.reduceToLong(ONE_TASK, (k, v) -> k + v, 5000000000L, Long::sum));
        System.out.println(map.reduceKeysToLong(ONE_TASK, k -> k, 5000000000L, Long::sum));
        System.out.println(map.reduceValuesToLong(ONE_TASK, v -> v, 5000000000L, Long::sum));
        System.out.println(map.reduceEntriesToLong(ONE_TASK, e -> e.getValue(), 5000000000L, Long::sum));
        System.out.println(map.reduceToDouble(ONE_TASK, (k, v) -> k + v, 1.25, Double::sum));
        System.out.println(map.reduceKeysToDouble(ONE_TASK, k -> k, 1.25, Double::sum));
        System.out.println(map.reduceValuesToDouble(ONE_TASK, v -> v, 1.25, Double::sum));
        System.out.println(map.reduceEntriesToDouble(ONE_TASK, e -> e.getValue(), 1.25, Double::sum));
        System.out.println(map.reduceKeysToInt(1, k -> k, 0, Integer::sum));
        try {
            map.forEachValue(ONE_TASK, v -> { throw new IllegalStateException("stop"); });
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

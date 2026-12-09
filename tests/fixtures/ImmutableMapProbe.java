import java.io.Serializable;
import java.util.AbstractMap;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

public class ImmutableMapProbe {
    private static final class Collision {
        private final int id;
        Collision(int id) { this.id = id; }
        public int hashCode() { return Integer.MIN_VALUE; }
        public boolean equals(Object other) {
            return other instanceof Collision && ((Collision) other).id == id;
        }
        public String toString() { return "key" + id; }
    }

    private static final class UnhashedKey {
        public int hashCode() { throw new IllegalStateException("unexpected hash"); }
    }

    private static final class ObservableMap extends LinkedHashMap<String, Integer> {
        int checks;
        int views;

        @Override
        public boolean isEmpty() {
            checks++;
            return super.isEmpty();
        }

        @Override
        public Set<Map.Entry<String, Integer>> entrySet() {
            views++;
            return super.entrySet();
        }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " accepted");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    private static void observe(String label, Map<String, Integer> map) {
        System.out.println(label + " " + map.size() + " " + map.isEmpty() + " "
                + map.containsKey("a") + " " + map.get("a") + " "
                + map.getOrDefault("missing", -9) + " " + map.containsValue(2));
        outcome(label + " null key", () -> map.get(null));
        outcome(label + " null value", () -> map.containsValue(null));
        outcome(label + " clear", map::clear);
        outcome(label + " remove absent", () -> map.remove("missing"));
        outcome(label + " entries clear", () -> map.entrySet().clear());
        outcome(label + " keys clear", () -> map.keySet().clear());
        outcome(label + " null entry", () -> map.entrySet().contains(null));
        outcome(label + " keys remove absent", () -> map.keySet().remove("missing"));
        outcome(label + " merge", () -> map.merge("a", 5, (a, b) -> a + b));
        outcome(label + " compute", () -> map.computeIfAbsent("a", ignored -> {
            throw new AssertionError("called mapping function");
        }));
    }

    public static void main(String[] args) {
        System.out.println("arities "
                + Map.of().size()
                + Map.of(1, 1).size()
                + Map.of(1, 1, 2, 2).size()
                + Map.of(1, 1, 2, 2, 3, 3).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9).size()
                + Map.of(1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10).size());
        observe("empty", Map.of());
        observe("single", Map.of("a", 1));
        observe("multi", Map.of("a", 1, "b", 2));
        var unhashed = new UnhashedKey();
        System.out.println("one key " + Map.of(unhashed, 7).get(unhashed));

        var collisions = Map.of(new Collision(1), 10, new Collision(2), 20,
                new Collision(3), 30, new Collision(4), 40);
        System.out.println("collisions " + collisions.get(new Collision(3)) + " "
                + collisions.get(new Collision(5)) + " "
                + collisions.entrySet().contains(Map.entry(new Collision(2), 20)));
        try {
            Map.of(new Collision(3), 7, new Collision(3), 8);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        outcome("null before duplicate", () -> Map.of("same", 1, "same", null));
        outcome("null singleton key", () -> Map.of(null, 1));
        outcome("null singleton value", () -> Map.of("x", null));
        outcome("null entry value", () -> Map.entry("x", null));
        outcome("null entries array", () -> Map.ofEntries((Map.Entry<?, ?>[]) null));
        outcome("null entries element", () -> Map.ofEntries((Map.Entry<?, ?>) null));

        var input = new LinkedHashMap<String, Integer>();
        input.put("a", 1);
        input.put("b", 2);
        var copy = Map.copyOf(input);
        System.out.println("same " + copy.equals(input) + " " + input.equals(copy)
                + " " + (copy.hashCode() == input.hashCode()) + " " + (Map.copyOf(copy) == copy));
        input.put("a", 9);
        System.out.println("snapshot " + copy.get("a") + " " + (copy.keySet() == copy.keySet())
                + " " + (copy.values() == copy.values()));
        input.put("null", null);
        outcome("copy null value", () -> Map.copyOf(input));
        outcome("copy null map", () -> Map.copyOf(null));
        var emptySource = new ObservableMap();
        System.out.println("empty copy " + Map.copyOf(emptySource).size()
                + " " + emptySource.checks + " " + emptySource.views);

        var mutable = new AbstractMap.SimpleEntry<>("a", 17);
        var entries = Map.ofEntries(mutable, Map.entry("b", 7));
        mutable.setValue(66);
        System.out.println("entry snapshot " + entries.get("a") + " "
                + entries.get("b") + " " + Map.ofEntries(mutable).get("a"));
        System.out.println("entry sizes " + Map.ofEntries().size() + " " + entries.size());
        var entry = Map.entry("label", 3);
        System.out.println("entry " + entry + " " + (entry instanceof Serializable));
        outcome("entry change", () -> entry.setValue(5));
        outcome("map entry change", () -> entries.entrySet().iterator().next().setValue(6));
        outcome("map iterator change", () -> {
            var iterator = entries.entrySet().iterator();
            iterator.next();
            iterator.remove();
        });
        outcome("view iterator exhausted", () -> Map.of().values().iterator().next());
        Integer[] values = entries.values().toArray(new Integer[0]);
        int valueSum = 0;
        for (int value : values) {
            valueSum += value;
        }
        var total = new int[1];
        entries.forEach((key, value) -> total[0] += key.length() + value);
        System.out.println("iterate " + values.length + " " + valueSum + " " + total[0]);
        System.out.println("return types " + (entries instanceof Serializable) + " "
                + (entries.keySet() instanceof Collection));
    }
}

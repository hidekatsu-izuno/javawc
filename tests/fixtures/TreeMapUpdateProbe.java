import java.util.*;

public class TreeMapUpdateProbe {
    static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) {
        TreeMap<String,String> m = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        System.out.println(m.putIfAbsent("b", null));
        System.out.println(m.computeIfPresent("B", (k,v) -> "wrong"));
        System.out.println(m.computeIfAbsent("B", k -> null));
        System.out.println(m.containsKey("b"));
        System.out.println(m.putIfAbsent("B", "old"));
        System.out.println(m.putIfAbsent("B", "wrong"));
        System.out.println(m.replace("B", new String("old"), "changed"));
        System.out.println(m.replace("b", "old", "wrong"));
        System.out.println(m.replace("b", null));
        System.out.println(m.replace("a", "missing"));
        System.out.println(m.replace("a", null, "missing"));
        System.out.println(m.merge("B", "value", (a,b) -> "wrong"));
        System.out.println(m.merge("c", "third", (a,b) -> "wrong"));
        System.out.println(m.computeIfAbsent("a", k -> k + "!"));
        System.out.println(m.computeIfAbsent("A", k -> "wrong"));
        System.out.println(m.compute("B", (k,v) -> k + v));
        System.out.println(m.computeIfPresent("C", (k,v) -> k + v));
        System.out.println(m.compute("d", (k,v) -> k + v));
        Map<String,String> view = m;
        view.forEach((k,v) -> System.out.println(k + "=" + v));
        m.replaceAll((k,v) -> k.equals("a") ? null : k + v);
        System.out.println(m);
        System.out.println(m.merge("b", "!", (a,b) -> a + b));
        System.out.println(m.merge("B", "x", (a,b) -> null));
        System.out.println(m.computeIfPresent("C", (k,v) -> null));
        System.out.println(m.compute("a", (k,v) -> null));
        System.out.println(m.compute("e", (k,v) -> null));
        System.out.println(m);
        attempt(() -> m.forEach((k,v) -> m.put("x", "1")));
        attempt(() -> m.replaceAll((k,v) -> { m.remove("x"); return "2"; }));
        attempt(() -> m.compute("d", (k,v) -> { m.put("y", "3"); return "4"; }));
        System.out.println(m);
        attempt(() -> m.computeIfAbsent("d", null));
        attempt(() -> m.merge("d", null, (a,b) -> a));
        m.clear();
        attempt(() -> m.forEach(null));
        attempt(() -> m.replaceAll(null));
        TreeMap<String,String> natural = new TreeMap<>();
        attempt(() -> natural.computeIfAbsent(null, k -> null));
        attempt(() -> natural.compute(null, (k,v) -> "x"));
        attempt(() -> natural.computeIfPresent(null, (k,v) -> null));
        System.out.println(natural.size());

        int[] comparisons = {0};
        TreeMap<String,String> counted = new TreeMap<>((a,b) -> {
            comparisons[0]++;
            return a.compareTo(b);
        });
        counted.put("b", "1");
        counted.computeIfAbsent("a", k -> "2");
        counted.merge("c", "3", (a,b) -> "wrong");
        System.out.println(counted + "/" + comparisons[0]);
        attempt(() -> counted.computeIfAbsent("d", k -> { counted.remove("b"); return k; }));
        attempt(() -> counted.computeIfPresent("a", (k,v) -> { counted.clear(); return v; }));
        counted.put("z", "1");
        attempt(() -> counted.merge("z", "2", (a,b) -> { counted.put("a", "3"); return null; }));
        System.out.println(counted);
        System.out.println(counted.compute("a", (k,v) -> { counted.put(k, "4"); return "5"; }));
        System.out.println(counted);

        TreeSet<String> set = new TreeSet<>();
        for (String key : new String[]{"b", "c", "a", "d", "a", "c"}) {
            System.out.println(set.add(key) + "/" + set.size());
        }
        System.out.println(set);
    }
}

import java.io.Serializable;
import java.util.AbstractMap;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;

@SuppressWarnings({"rawtypes", "unchecked"})
public final class CheckedMapProbe {
    public static void main(String[] args) {
        Map backing = new LinkedHashMap();
        Map checked = Collections.checkedMap(backing, String.class, Number.class);
        System.out.println(checked.getClass().getName() + " " + (checked instanceof Serializable)
                + " " + (checked.keySet() == backing.keySet()) + " " + (checked.values() == backing.values()));
        checked.put("one", 1);
        checked.put("two", 2L);
        checked.put(null, null);
        backing.put("three", 3);
        System.out.println("live " + checked + " " + checked.equals(backing) + " " + backing.equals(checked)
                + " " + (checked.hashCode() == backing.hashCode()) + " " + checked.containsValue(2L));
        System.out.println("lookup " + checked.get(3) + " " + checked.getOrDefault(3, "fallback")
                + " " + checked.remove(3) + " " + checked.containsKey(null));
        outcome("key", () -> checked.put(4, 4));
        outcome("value", () -> checked.put("bad", "wrong"));
        outcome("occupied putIfAbsent", () -> checked.putIfAbsent("one", "wrong"));
        outcome("absent replace", () -> checked.replace("unseen", "wrong"));
        outcome("mismatched replace", () -> checked.replace("one", 99, "wrong"));
        System.out.println("old value " + checked.replace("one", "wrong", 8));
        System.out.println("replace " + checked.replace("one", 1, 8) + " " + checked.replace("one", 9));

        Map batch = new LinkedHashMap();
        batch.put("valid", 6);
        batch.put("invalid", new Object());
        outcome("invalid batch", () -> checked.putAll(batch));
        System.out.println("no partial write " + checked.containsKey("valid"));
        batch.remove("invalid");
        checked.putAll(batch);
        outcome("null map", () -> Collections.checkedMap(null, String.class, Number.class));
        outcome("null class", () -> Collections.checkedMap(backing, null, Number.class));

        int[] called = {0};
        System.out.println("compute " + checked.computeIfAbsent("absent", key -> { called[0]++; return 5; })
                + " " + checked.computeIfAbsent("absent", key -> { called[0]++; return "wrong"; })
                + " " + called[0]);
        outcome("computed value", () -> checked.computeIfAbsent("invalid", key -> "wrong"));
        outcome("computed key", () -> checked.computeIfAbsent(3, key -> { called[0]++; return null; }));
        outcome("null mapper", () -> checked.computeIfAbsent("absent", (Function) null));
        outcome("present result", () -> checked.computeIfPresent("one", (k, v) -> "wrong"));
        outcome("merged argument", () -> checked.merge("one", "wrong", (a, b) -> 12));
        outcome("merged result", () -> checked.merge("one", 3, (a, b) -> "wrong"));
        System.out.println("computed null " + checked.compute("one", (k, v) -> null)
                + " " + checked.containsKey("one") + " " + called[0]);
        System.out.println("merge " + checked.merge("valid", 4, (a, b) -> ((Number) a).intValue() + (int) b));
        outcome("replaceAll result", () -> checked.replaceAll((k, v) -> "wrong"));
        checked.replaceAll((k, v) -> v == null ? -1L : ((Number) v).longValue() + 1);
        System.out.println("replaceAll " + checked);
        checked.forEach((key, value) -> System.out.println("entry " + key + "=" + value));

        Set entries = checked.entrySet();
        System.out.println("entry set " + (entries == checked.entrySet()) + " " + entries.equals(backing.entrySet())
                + " " + (entries.hashCode() == backing.entrySet().hashCode())
                + " " + entries.contains(new AbstractMap.SimpleEntry("valid", 11L))
                + " " + entries.contains("bad") + " " + entries.remove("bad"));
        Iterator iterator = entries.iterator();
        Map.Entry entry = (Map.Entry) iterator.next();
        System.out.println("wrapped " + entry.getClass().getName() + " " + entry + " "
                + entry.equals(new AbstractMap.SimpleImmutableEntry(entry.getKey(), entry.getValue())));
        outcome("entry value", () -> entry.setValue("wrong"));
        System.out.println("entry write-through " + entry.setValue(21) + " " + backing.get(entry.getKey()));
        iterator.remove();
        System.out.println("entry remove " + checked.containsKey(entry.getKey()));
        Object[] plain = entries.toArray();
        Map.Entry[] target = new Map.Entry[8];
        Map.Entry[] typed = (Map.Entry[]) entries.toArray(target);
        System.out.println("entry arrays " + (target == typed) + " " + Arrays.toString(plain)
                + " " + (target[plain.length] == null));
        outcome("plain array value", () -> ((Map.Entry) plain[0]).setValue("wrong"));
        outcome("typed array value", () -> typed[1].setValue("wrong"));
        outcome("entry stream value", () -> ((Map.Entry) entries.stream().findFirst().get()).setValue("wrong"));
        outcome("entry add", () -> entries.add(new AbstractMap.SimpleImmutableEntry("outside", 9)));
        System.out.println("view removal " + entries.removeAll(Collections.singleton(
                new AbstractMap.SimpleImmutableEntry("valid", 11L))) + " "
                + checked.keySet().remove("absent") + " " + backing);

        Map concurrent = Collections.checkedMap(new ConcurrentHashMap(), String.class, Number.class);
        concurrent.computeIfAbsent("one", key -> 1);
        concurrent.compute("one", (k, v) -> (int) v + 1);
        outcome("concurrent result", () -> concurrent.compute("one", (k, v) -> "wrong"));
        outcome("concurrent null", () -> concurrent.put("null", null));
        System.out.println("concurrent " + concurrent.get("one"));

        Map merge = Collections.checkedMap(new LinkedHashMap(), String.class, Number.class);
        merge.put("present", 1);
        outcome("merged argument with null result", () -> merge.merge("present", "wrong", (a, b) -> null));
        outcome("merged argument with absent key", () -> merge.merge("absent", "wrong", (a, b) -> 1));
        System.out.println("merge state " + merge.containsKey("present") + " " + merge.get("absent"));

        Map arrays = Collections.checkedMap(new LinkedHashMap(), CharSequence.class, String[].class);
        arrays.put("value", new String[] {"ok"});
        outcome("array value", () -> arrays.put("invalid", new Object[] {"wrong"}));
        System.out.println("arrays " + Arrays.toString((String[]) arrays.get("value")));
    }

    private static void outcome(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " succeeded");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName()
                    + (failure instanceof ClassCastException ? " " + failure.getMessage() : ""));
        }
    }
}

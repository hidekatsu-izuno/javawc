import java.util.*;

public class AbstractMapProbe {
    static final class Mutable extends AbstractMap<String, String> implements Cloneable {
        final LinkedHashMap<String,String> data = new LinkedHashMap<>();
        public Set<Entry<String,String>> entrySet() { return data.entrySet(); }
        public String put(String key, String value) { return data.put(key, value); }
        public Mutable copy() throws CloneNotSupportedException { return (Mutable) super.clone(); }
    }

    static final class ReadOnly extends AbstractMap<String, String> {
        public Set<Entry<String,String>> entrySet() {
            return Collections.<Entry<String,String>>singleton(new SimpleImmutableEntry<>("key", "value"));
        }
    }

    static void check(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        Mutable original = new Mutable();
        Map<String,String> map = original;
        Set<String> keys = map.keySet();
        Collection<String> values = map.values();
        System.out.println(map.size() + "/" + map.isEmpty() + "/" + keys.isEmpty());
        map.put(null, "x");
        map.put("one", null);
        map.put("two", "x");
        map.putAll(Collections.singletonMap("three", "z"));
        System.out.println(map + " " + keys + " " + values);
        System.out.println(map.containsKey(null) + "/" + map.containsValue(null) + "/" + map.get(null));
        System.out.println(map.containsKey("one") + "/" + map.get("one") + "/" + map.containsValue("z"));
        System.out.println(keys.contains("two") + "/" + values.contains("x") + "/" + map.get("missing"));
        System.out.println(map.remove("missing") + "/" + map.remove("three") + "/" + map.size());
        System.gc();
        System.out.println((keys == map.keySet()) + "/" + (values == map.values()));
        Mutable copy = original.copy();
        System.out.println((keys == copy.keySet()) + "/" + (values == copy.values()) + "/" + copy.equals(map));
        Iterator<String> it = keys.iterator();
        check(() -> it.remove());
        System.out.println(it.next());
        it.remove();
        System.out.println(values.remove("x") + "/" + map);
        System.out.println(keys.remove("one") + "/" + map.isEmpty());
        map.put("last", "value");
        values.clear();
        System.out.println(keys.size() + "/" + map.isEmpty());
        ReadOnly ro = new ReadOnly();
        System.out.println(ro.size() + "/" + ro.get("key") + "/" + ro.remove("absent"));
        check(() -> ro.put("a", "b"));
        check(() -> ro.remove("key"));
        check(() -> ro.clear());
        check(() -> ro.values().add("a"));
        check(() -> ro.keySet().remove("key"));
        check(() -> ro.putAll(Collections.emptyMap()));
        check(() -> ro.putAll(Collections.singletonMap("a","b")));
        System.out.println(ro);
    }
}

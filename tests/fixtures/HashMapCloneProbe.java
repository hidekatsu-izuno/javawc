import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;

public class HashMapCloneProbe {
    static class Tagged extends LinkedHashMap<String, Integer> {
        final int tag = 42;
        int inserts;
        Tagged() { super(16, 0.75f, true); }
        protected boolean removeEldestEntry(Map.Entry<String, Integer> entry) {
            inserts++;
            return false;
        }
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) {
        HashMap<String, Object> source = new HashMap<>();
        Object shared = new Object();
        source.put(null, shared);
        source.put("value", null);
        source.keySet();
        source.values();
        source.entrySet();
        HashMap<String, Object> copy = (HashMap<String, Object>) source.clone();
        System.out.println(copy != source);
        System.out.println(copy.get(null) == shared);
        System.out.println(copy.containsKey("value"));
        System.out.println(copy.keySet() != source.keySet());
        System.out.println(copy.values() != source.values());
        System.out.println(copy.entrySet() != source.entrySet());
        copy.remove(null);
        copy.entrySet().iterator().next().setValue(shared);
        System.out.println(source.size());
        System.out.println(source.get("value") == null);
        Tagged ordered = new Tagged();
        ordered.put("one", 1);
        ordered.put("two", 2);
        ordered.put("three", 3);
        ordered.get("one");
        Tagged duplicate = (Tagged) ordered.clone();
        System.out.println(duplicate.getClass() == Tagged.class);
        System.out.println(duplicate.tag);
        System.out.println(duplicate.inserts);
        System.out.println(duplicate.keySet());
        duplicate.get("two");
        System.out.println(duplicate.keySet());
        duplicate.clear();
        System.out.println(ordered.keySet());
        System.out.println(((HashMap<?,?>) new HashMap<>().clone()).isEmpty());
    }
}

import java.util.*;

public class HashMapCopyProbe {
    private static final class Empty extends AbstractMap<Integer, String> {
        public int size() { return 0; }
        public Set<Entry<Integer, String>> entrySet() { throw new AssertionError(); }
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) {
        // These hashes occupy distinct buckets, but changing capacity changes their order.
        HashMap<Integer, String> source = new HashMap<>(64);
        source.put(2, "two");
        source.put(5, "five");
        System.out.println(source.keySet());
        System.out.println(new HashMap<>(source).keySet());
        System.out.println(((HashMap<Integer, String>) source.clone()).keySet());
        HashMap<Integer, String> fresh = new HashMap<>();
        fresh.putAll(source);
        System.out.println(fresh.keySet());
        HashMap<Integer, String> reserved = new HashMap<>(64);
        reserved.putAll(source);
        System.out.println(reserved.keySet());
        HashSet<Integer> set = new HashSet<>(64);
        set.addAll(source.keySet());
        System.out.println(set.clone());
        HashMap<Integer, String> grown = new HashMap<>(2);
        grown.put(-1, "before");
        for (int i = 0; i < 40; i++) source.put(i, "n" + i);
        grown.putAll(source);
        grown.putAll(grown);
        System.out.println(grown.size() + "/" + grown.get(-1) + "/" + grown.get(39));
        fresh.putAll(new Empty());
        System.out.println(new HashMap<>(new Empty()).size());
    }
}

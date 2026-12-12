import java.util.Collections;
import java.util.SortedMap;
import java.util.TreeMap;

public class UnmodifiableSortedMapProbe {
    public static void main(String[] args) {
        TreeMap<String, String> source = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        source.put("Beta", "2");
        source.put("alpha", "1");
        source.put("GAMMA", "3");
        SortedMap<String, String> map = Collections.unmodifiableSortedMap(source);
        System.out.println(map.firstKey() + "/" + map.lastKey() + "/" + map.get("ALPHA"));
        System.out.println(map.comparator() == source.comparator());
        System.out.println(Collections.unmodifiableSortedMap(map) == map);
        System.out.println(Collections.unmodifiableMap(map) == map);
        SortedMap<String, String> range = map.subMap("B", "G");
        source.put("delta", "4");
        System.out.println(range.size() + "/" + range.firstKey() + "/" + range.lastKey());
        System.out.println(map.headMap("b").size() + "/" + map.tailMap("delta").size());
        try { range.put("c", "5"); } catch (UnsupportedOperationException e) { System.out.println("put"); }
        try { range.entrySet().iterator().next().setValue("6"); }
        catch (UnsupportedOperationException e) { System.out.println("entry"); }
        try { map.headMap("d").clear(); } catch (UnsupportedOperationException e) { System.out.println("clear"); }
        try { Collections.unmodifiableSortedMap(null); } catch (NullPointerException e) { System.out.println("null"); }
        System.out.println(source.size() + "/" + source.get("beta"));
    }
}

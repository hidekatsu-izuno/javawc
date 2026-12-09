import java.util.LinkedHashMap;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.SequencedCollection;
import java.util.SequencedMap;
import java.util.SequencedSet;

public class SequencedMapProbe {
    static class CheckedMap extends LinkedHashMap<String, String> {
        @Override public String put(String key, String value) {
            if (key.equals("reject")) throw new IllegalArgumentException();
            return super.put(key, value);
        }
    }

    static void dump(Map<String, String> map) {
        map.forEach((k, v) -> System.out.print(k + "=" + v + " "));
        System.out.println();
    }

    public static void main(String[] args) {
        SequencedMap<String, String> map = LinkedHashMap.newLinkedHashMap(3);
        System.out.println(map.firstEntry() == null && map.pollLastEntry() == null);
        map.put(null, "N");
        map.put("b", "B");
        map.put("c", "C");
        map.putFirst("c", "X");
        map.putLast(null, null);
        SequencedMap<String, String> reversed = map.reversed();
        System.out.println(reversed.reversed() == map);
        reversed.put("d", "D");
        reversed.putLast("e", "E");
        reversed.putFirst("b", "BB");
        dump(map);
        dump(reversed);
        Map.Entry<String, String> snapshot = map.firstEntry();
        System.out.println(snapshot.getClass().getName());
        map.put("e", "NEW");
        System.out.println(snapshot.getValue());
        try {
            snapshot.setValue("mutate");
        } catch (UnsupportedOperationException ex) {
            System.out.println("immutable");
        }
        System.out.println(reversed.lastEntry().getValue());
        System.out.println(reversed.pollLastEntry().getKey());
        SequencedSet<String> keys = map.sequencedKeySet();
        SequencedCollection<String> values = reversed.sequencedValues();
        System.out.println(keys.reversed().reversed() == keys);
        System.out.println(keys.getFirst());
        System.out.println(values.removeFirst());
        map.put("same", "D");
        values.remove("D");
        try {
            reversed.sequencedEntrySet().getLast().setValue("first");
        } catch (UnsupportedOperationException ex) {
            System.out.println("endpoint snapshot");
            map.sequencedEntrySet().getFirst().setValue("first");
        }
        reversed.replaceAll((k, v) -> {
            System.out.println(k);
            return v + "!";
        });
        dump(map);
        dump(reversed);
        map.clear();
        try {
            keys.getFirst();
        } catch (NoSuchElementException ex) {
            System.out.println("empty");
        }
        LinkedHashMap<String, String> access = new LinkedHashMap<>(4, 0.75f, true);
        access.put("x", "X");
        access.put("y", "Y");
        access.putFirst("z", "Z");
        access.reversed().get("z");
        dump(access);
        CheckedMap checked = new CheckedMap();
        checked.put("x", "X");
        try {
            checked.putFirst("reject", "");
        } catch (IllegalArgumentException ex) {
            checked.put("y", "Y");
        }
        dump(checked);
    }
}

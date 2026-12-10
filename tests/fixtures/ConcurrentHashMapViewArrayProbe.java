import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

public class ConcurrentHashMapViewArrayProbe {
    public static void main(String[] args) {
        ConcurrentHashMap<String, String> map = new ConcurrentHashMap<>();
        map.put("a", "one");
        map.put("b", "two");
        Collection<String> values = map.values();
        Object[] plain = values.toArray();
        Arrays.sort(plain);
        System.out.println(plain.getClass().getName() + ':' + Arrays.toString(plain));
        String[] target = {"W", "X", "Y", "Z"};
        String[] typed = values.toArray(target);
        Arrays.sort(typed, 0, 2);
        System.out.println((typed == target) + ":" + Arrays.toString(typed));
        ArrayList<String> copy = new ArrayList<>(values);
        map.put("c", "three");
        Object[] fresh = values.toArray();
        Arrays.sort(fresh);
        System.out.println(copy.size() + ":" + Arrays.toString(fresh));
        String[] keys = map.keySet().toArray(new String[0]);
        Arrays.sort(keys);
        System.out.println(keys.getClass().getName() + ":" + String.join(",", keys));
        @SuppressWarnings("unchecked")
        Map.Entry<String, String>[] entries = map.entrySet().toArray(new Map.Entry[0]);
        System.out.println(entries.getClass().getName() + ":" + entries.length);
        for (Map.Entry<String, String> entry : entries) {
            if (entry.getKey().equals("a")) entry.setValue("updated");
        }
        System.out.println(map.get("a"));
        try {
            values.toArray(new Integer[0]);
        } catch (ArrayStoreException expected) {
            System.out.println("store check");
        }
        try {
            values.toArray((String[]) null);
        } catch (NullPointerException expected) {
            System.out.println("null target");
        }
        map.clear();
        System.out.println(new ArrayList<>(values).size());
    }
}

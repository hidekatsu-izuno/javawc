import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.Collections;
import java.util.NavigableMap;
import java.util.NavigableSet;
import java.util.TreeMap;
import java.util.TreeSet;

public final class SerializedNavigableProbe {
    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            TreeMap<String, String> map = new TreeMap<>();
            TreeSet<String> set = new TreeSet<>();
            map.put("a", "first");
            set.add("a");
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            out.writeObject(new Object[] {Collections.unmodifiableNavigableMap(map), map,
                    Collections.unmodifiableNavigableSet(set), set,
                    Collections.emptySortedMap(), Collections.emptyNavigableMap(),
                    Collections.emptySortedSet(), Collections.emptyNavigableSet()});
            out.flush();
            return;
        }
        Object[] data = (Object[]) new ObjectInputStream(System.in).readObject();
        NavigableMap<String, String> map = (NavigableMap<String, String>) data[0];
        NavigableSet<String> set = (NavigableSet<String>) data[2];
        ((TreeMap<String, String>) data[1]).put("b", "last");
        ((TreeSet<String>) data[3]).add("b");
        System.out.println(map.firstKey() + "/" + map.lastKey() + "/" + set.first() + "/" + set.last());
        System.out.println((data[4] == data[5]) + "/" + (data[4] == Collections.emptySortedMap())
                + "/" + (data[6] == data[7]) + "/" + (data[6] == Collections.emptySortedSet()));
        try {
            map.pollFirstEntry();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable map");
        }
        try {
            set.pollLast();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable set");
        }
    }
}

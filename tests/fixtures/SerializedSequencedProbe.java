import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.SequencedCollection;
import java.util.SequencedMap;
import java.util.SequencedSet;

public final class SerializedSequencedProbe {
    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            ArrayList<String> list = new ArrayList<>();
            LinkedHashSet<String> set = new LinkedHashSet<>();
            LinkedHashMap<String, String> map = new LinkedHashMap<>();
            list.add("first");
            set.add("first");
            map.put("first", "a");
            ObjectOutputStream out = new ObjectOutputStream(System.out);
            out.writeObject(new Object[] {Collections.unmodifiableSequencedCollection(list), list,
                    Collections.unmodifiableSequencedSet(set), set,
                    Collections.unmodifiableSequencedMap(map), map});
            out.flush();
            return;
        }
        Object[] data = (Object[]) new ObjectInputStream(System.in).readObject();
        SequencedCollection<String> list = (SequencedCollection<String>) data[0];
        SequencedSet<String> set = (SequencedSet<String>) data[2];
        SequencedMap<String, String> map = (SequencedMap<String, String>) data[4];
        ((ArrayList<String>) data[1]).add("last");
        ((LinkedHashSet<String>) data[3]).add("last");
        ((LinkedHashMap<String, String>) data[5]).put("last", "b");
        System.out.println(list.getFirst() + "/" + list.getLast() + "/" + set.getFirst() + "/"
                + set.getLast() + "/" + map.firstEntry().getKey() + "/" + map.lastEntry().getKey());
        try {
            list.removeLast();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable list");
        }
        try {
            set.removeLast();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable set");
        }
        try {
            map.pollFirstEntry();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable map");
        }
    }
}

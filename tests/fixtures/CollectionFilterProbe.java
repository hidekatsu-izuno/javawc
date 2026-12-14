import java.io.*;
import java.util.*;

public class CollectionFilterProbe {
    static void check(Object value) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(value);
        }
        System.out.print(value.getClass().getSimpleName() + " ");
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            in.setObjectInputFilter(info -> {
                if (info.arrayLength() < 0) return ObjectInputFilter.Status.UNDECIDED;
                System.out.print(info.serialClass().getName() + "/" + info.arrayLength() + "/"
                    + info.depth() + "/" + info.references() + "/" + info.streamBytes());
                return ObjectInputFilter.Status.REJECTED;
            });
            in.readObject();
            System.out.println("read");
        } catch (InvalidClassException expected) {
            System.out.println(" rejected");
        }
    }

    public static void main(String[] args) throws Exception {
        for (int n : new int[] {0, 1, 12, 13}) {
            List<String> list = new ArrayList<>();
            Map<String, String> map = new HashMap<>();
            for (int i = 0; i < n; i++) {
                String key = "k" + i;
                list.add(key);
                map.put(key, "v");
            }
            check(list);
            check(new ArrayDeque<>(list));
            check(new PriorityQueue<>(list));
            check(map);
            check(new HashSet<>(list));
            check(new IdentityHashMap<>(map));
            check(new Hashtable<>(map));
        }
    }
}

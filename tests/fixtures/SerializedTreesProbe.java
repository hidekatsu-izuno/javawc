import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.util.Comparator;
import java.util.TreeMap;
import java.util.TreeSet;

public class SerializedTreesProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            Order order = new Order("reverse");
            TreeMap<String, Object> map = new TreeMap<>(order);
            TreeSet<String> set = new TreeSet<>(order);
            for (String key : new String[] {"a", "d", "c", "b", "e"}) {
                set.add(key);
            }
            map.put("self", map);
            map.put("set", set);
            map.put("unset", null);
            map.put(null, new Owner(map));
            TreeMap<String, String> natural = new TreeMap<>();
            natural.put("second", "2");
            natural.put("first", "1");
            TreeSet<String> naturalSet = new TreeSet<>();
            naturalSet.add("second");
            naturalSet.add("first");
            TreeSet<String> range = (TreeSet<String>) set.subSet("d", true, "b", true);
            QuietSet quiet = new QuietSet();
            quiet.add("ordinary");
            quiet.quiet = true;
            CountingMap observed = new CountingMap();
            observed.put("watched", "mapping");
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.writeObject(new Object[] {map, set, order, natural, naturalSet,
                                               range, quiet, observed});
            }
            if (observed.entrySetCalls != 1) {
                throw new AssertionError("TreeMap writeObject must use virtual entrySet");
            }
            return;
        }
        try (ObjectInputStream in = new ObjectInputStream(System.in)) {
            Object[] graph = (Object[]) in.readObject();
            check(graph);
        }
    }

    @SuppressWarnings("unchecked")
    private static void check(Object[] graph) {
        TreeMap<String, Object> map = (TreeMap<String, Object>) graph[0];
        TreeSet<String> set = (TreeSet<String>) graph[1];
        Order order = (Order) graph[2];
        TreeMap<String, String> natural = (TreeMap<String, String>) graph[3];
        TreeSet<String> naturalSet = (TreeSet<String>) graph[4];
        TreeSet<String> range = (TreeSet<String>) graph[5];
        QuietSet quiet = (QuietSet) graph[6];
        CountingMap observed = (CountingMap) graph[7];
        System.out.println("comparisons=" + order.calls);
        System.out.println("comparator=" + order.label + "/"
                + (map.comparator() == order) + "/" + (set.comparator() == order)
                + "/" + (range.comparator() == order));
        Owner backReference = (Owner) map.get(null);
        System.out.println("mapping=" + map.keySet() + "/" + (map.get("self") == map)
                + "/" + (map.get("set") == set) + "/" + (map.get("unset") == null)
                + "/" + (backReference.map == map) + "/" + backReference.sizeWhileReading);
        System.out.println("set=" + set + "/" + set.lower("c") + "/" + set.higher("c"));
        System.out.println("natural=" + natural + "/" + naturalSet + "/"
                + (natural.comparator() == null) + "/" + (naturalSet.comparator() == null));
        System.out.println("range=" + range + "/" + range.add("outside") + "/" + range);
        System.out.println("subclasses=" + quiet + "/" + observed + "/" + observed.entrySetCalls);
        map.put("extra", "new");
        set.remove("c");
        System.out.println("changed=" + map.firstKey() + "/" + map.get("extra") + "/" + set);
        for (Class<?> type : new Class<?>[] {TreeMap.class, TreeSet.class}) {
            ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
            System.out.println(type.getName() + "/" + descriptor.getSerialVersionUID()
                    + "/" + descriptor.getFields().length);
        }
    }

    private static final class Order implements Comparator<String>, Serializable {
        private static final long serialVersionUID = 46L;
        private final String label;
        private transient int calls;

        Order(String label) {
            this.label = label;
        }

        @Override
        public int compare(String left, String right) {
            calls++;
            if (left == null) return right == null ? 0 : 1;
            if (right == null) return -1;
            return right.compareTo(left);
        }
    }

    private static final class Owner implements Serializable {
        private static final long serialVersionUID = 59L;
        private final TreeMap<String, Object> map;
        private transient int sizeWhileReading;

        Owner(TreeMap<String, Object> map) {
            this.map = map;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeWhileReading = map.size();
        }
    }

    private static final class QuietSet extends TreeSet<String> {
        private static final long serialVersionUID = 62L;
        private transient boolean quiet;

        @Override
        public java.util.Iterator<String> iterator() {
            if (quiet) throw new AssertionError("TreeSet writeObject called an override");
            return super.iterator();
        }
    }

    private static final class CountingMap extends TreeMap<String, String> {
        private static final long serialVersionUID = 71L;
        private transient int entrySetCalls;

        @Override
        public java.util.Set<java.util.Map.Entry<String, String>> entrySet() {
            entrySetCalls++;
            return super.entrySet();
        }
    }
}

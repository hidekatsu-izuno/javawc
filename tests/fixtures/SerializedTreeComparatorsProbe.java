import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.Collections;
import java.util.Comparator;
import java.util.NavigableSet;
import java.util.TreeMap;
import java.util.TreeSet;

public class SerializedTreeComparatorsProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            TreeSet<String> natural = new TreeSet<>();
            TreeSet<String> custom = new TreeSet<>(new ByLength());
            TreeMap<String, String> map = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
            for (String item : new String[] {"b", "ccc", "dd", "Aa", "eeee"}) {
                natural.add(item);
                custom.add(item);
                map.put(item, item);
            }
            NavigableSet<String> naturalDesc = natural.descendingSet();
            NavigableSet<String> customDesc = custom.subSet("b", false, "eeee", false).descendingSet();
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.writeObject(new Object[] {naturalDesc, naturalDesc.comparator(), customDesc,
                    customDesc.comparator(), custom.comparator(), map, String.CASE_INSENSITIVE_ORDER});
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                Object[] values = (Object[]) in.readObject();
                TreeSet<?> natural = (TreeSet<?>) values[0];
                TreeSet<?> custom = (TreeSet<?>) values[2];
                TreeMap<?, ?> map = (TreeMap<?, ?>) values[5];
                System.out.println("natural=" + natural + "/" + (natural.comparator() == values[1])
                    + "/" + (values[1] == Collections.reverseOrder()));
                System.out.println("custom=" + custom + "/" + (custom.comparator() == values[3])
                    + "/" + (custom.comparator().reversed() == values[4]));
                System.out.println("case=" + map + "/" + (map.comparator() == values[6])
                    + "/" + (values[6] == String.CASE_INSENSITIVE_ORDER) + "/" + map.get("aA"));
            }
        }
    }
    private static final class ByLength implements Comparator<String>, Serializable {
        private static final long serialVersionUID = 5L;
        @Override
        public int compare(String first, String second) {
            int n = Integer.compare(first.length(), second.length());
            return n == 0 ? first.compareTo(second) : n;
        }
    }
}

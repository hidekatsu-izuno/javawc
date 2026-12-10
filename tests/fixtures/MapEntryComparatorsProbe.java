import java.io.Serializable;
import java.lang.reflect.Method;
import java.util.AbstractMap.SimpleEntry;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Map;

public final class MapEntryComparatorsProbe {
    private static final StringBuilder accesses = new StringBuilder();

    private static final class Entry implements Map.Entry<String, Integer> {
        private final String name;
        private final String key;
        private final int value;

        Entry(String name, String key, int value) {
            this.name = name;
            this.key = key;
            this.value = value;
        }

        public String getKey() {
            accesses.append(name).append('K');
            return key;
        }

        public Integer getValue() {
            accesses.append(name).append('V');
            return value;
        }

        public Integer setValue(Integer replacement) {
            throw new UnsupportedOperationException();
        }
    }

    private static void expect(Runnable operation) {
        try {
            operation.run();
            System.out.println("unexpected success");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) throws Exception {
        List<Map.Entry<String, Integer>> entries = new ArrayList<>(Arrays.asList(
                new SimpleEntry<>("b", 1), new SimpleEntry<>("a", 3), new SimpleEntry<>("c", 2)));
        Collections.sort(entries, Map.Entry.comparingByKey());
        System.out.println(entries);
        Collections.sort(entries, Map.Entry.comparingByValue());
        System.out.println(entries);
        Collections.sort(entries, Map.Entry.comparingByKey(Comparator.reverseOrder()));
        System.out.println(entries);
        Collections.sort(entries, Map.Entry.comparingByValue(Comparator.reverseOrder()));
        System.out.println(entries);

        Comparator<Map.Entry<String, Integer>> keyOrder =
                Map.Entry.comparingByKey(Comparator.nullsLast(Comparator.naturalOrder()));
        Comparator<Map.Entry<String, Integer>> valueOrder = Map.Entry.comparingByValue();
        Entry first = new Entry("a", null, 3);
        Entry second = new Entry("b", "key", 6);
        System.out.println(Integer.signum(keyOrder.compare(first, second)) + "|" + accesses);
        accesses.setLength(0);
        System.out.println(Integer.signum(valueOrder.compare(first, second)) + "|" + accesses);
        accesses.setLength(0);
        expect(() -> Map.Entry.<String, Integer>comparingByKey().compare(first, second));
        System.out.println(accesses);
        expect(() -> Map.Entry.comparingByKey(null));
        expect(() -> Map.Entry.comparingByValue(null));
        expect(() -> valueOrder.compare(null, second));
        expect(() -> ((Comparator) valueOrder).compare("wrong type", second));
        System.out.println((keyOrder instanceof Serializable) + "|" + (valueOrder instanceof Serializable));

        Method comparing = Map.Entry.class.getMethod("comparingByKey", Comparator.class);
        System.out.println(comparing.getTypeParameters()[0].getName() + "|" + comparing.getTypeParameters()[1].getName());
        System.out.println(comparing.getGenericReturnType().getTypeName());
    }
}

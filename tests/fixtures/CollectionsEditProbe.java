import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;

public class CollectionsEditProbe {
    private static final StringBuilder trace = new StringBuilder();

    private static class Tracked extends AbstractList<String> {
        final ArrayList<String> values = new ArrayList<>();
        final String name;
        int failAt = -1;

        Tracked(String name, int size, String fill) {
            this.name = name;
            for (int i = 0; i < size; i++) values.add(fill);
        }

        @Override
        public int size() {
            trace.append(name).append('#');
            return values.size();
        }

        @Override
        public String get(int index) {
            trace.append(name).append('g');
            return values.get(index);
        }

        @Override
        public String set(int index, String element) {
            trace.append(name).append('s');
            if (index == failAt) throw new IllegalStateException("set failed");
            return values.set(index, element);
        }

        @Override
        public List<String> subList(int fromIndex, int toIndex) {
            trace.append(name).append('[').append(fromIndex).append(',').append(toIndex).append(']');
            return values.subList(fromIndex, toIndex);
        }

        @Override
        public ListIterator<String> listIterator() {
            trace.append(name).append('i');
            ListIterator<String> delegate = values.listIterator();
            return new ListIterator<String>() {
                public boolean hasNext() { return delegate.hasNext(); }
                public boolean hasPrevious() { return delegate.hasPrevious(); }
                public int nextIndex() { return delegate.nextIndex(); }
                public int previousIndex() { return delegate.previousIndex(); }
                public String previous() { return delegate.previous(); }
                public void remove() { delegate.remove(); }
                public void add(String value) { delegate.add(value); }

                public String next() {
                    trace.append(name).append('n');
                    return delegate.next();
                }

                public void set(String value) {
                    trace.append(name).append('w');
                    delegate.set(value);
                }
            };
        }
    }

    private static final class Indexed extends Tracked implements RandomAccess {
        Indexed(String name, int size, String fill) { super(name, size, fill); }
    }

    private static final class HugeIndexed extends AbstractList<Integer> implements RandomAccess {
        private int sets;

        public int size() { return Integer.MAX_VALUE; }
        public Integer get(int index) { return index; }
        public Integer set(int index, Integer value) {
            if (++sets == 2) throw new IllegalStateException(Integer.toString(index));
            return index;
        }
    }

    private static final class Asymmetric {
        int checks;
        public boolean equals(Object other) {
            checks++;
            return other == null || "match".equals(other);
        }
    }

    private static void start() {
        trace.setLength(0);
    }

    private static void show(String label, Object result) {
        System.out.println(label + "|" + result + "|" + trace.toString());
    }

    private static void fill(Tracked list) {
        start();
        Collections.fill(list, "filled");
        show("fill", list.values.get(0) + ":" + list.values.get(list.values.size() - 1));
    }

    private static void copy(Tracked target, Tracked source) {
        start();
        Collections.copy(target, source);
        show("copy", target.values);
    }

    private static void replace(Tracked list) {
        start();
        boolean changed = Collections.replaceAll(list, "old", "new");
        show("replace", changed + ":" + list.values.get(0));
    }

    private static void rotate(Tracked list, int distance) {
        int size = list.values.size();
        for (int i = 0; i < size; i++) list.values.set(i, Integer.toString(i));
        start();
        Collections.rotate(list, distance);
        show("rotate", list.values.get(0) + ":" + list.values.get(size - 1));
    }

    private static void rotations() throws Exception {
        rotate(new Tracked("x", 99, "old"), 5);
        rotate(new Tracked("x", 100, "old"), -5);
        rotate(new Indexed("x", 100, "old"), Integer.MIN_VALUE);
        rotate(new Tracked("x", 100, "old"), Integer.MIN_VALUE);

        List<Integer> linked = new LinkedList<>();
        for (int i = 0; i < 128; i++) linked.add(i);
        Collections.rotate(linked, 62);
        System.out.println("rotated linked|" + linked.get(0) + ":" + linked.get(62) + ":" + linked.get(127));

        List<Integer> backed = new ArrayList<>(Arrays.asList(0, 1, 2, 3, 4, 5));
        Collections.rotate(backed.subList(1, 5), -1);
        System.out.println("rotated view|" + backed);

        List<Integer> immutable = Collections.unmodifiableList(Arrays.asList(0, 1));
        Collections.rotate(Collections.emptyList(), Integer.MIN_VALUE);
        Collections.rotate(immutable, 2);
        try {
            Collections.rotate(immutable, 1);
        } catch (UnsupportedOperationException expected) {
            System.out.println("rotated immutable|UnsupportedOperationException");
        }
        try {
            Collections.rotate(new HugeIndexed(), Integer.MAX_VALUE - 2);
        } catch (IllegalStateException expected) {
            System.out.println("rotation large indices|" + expected.getMessage());
        }
        System.out.println(Collections.class.getMethod("rotate", List.class, int.class).toGenericString());
    }

    public static void main(String[] args) throws Exception {
        fill(new Tracked("x", 24, "old"));
        fill(new Tracked("x", 25, "old"));
        fill(new Indexed("x", 25, "old"));
        copy(new Tracked("d", 10, "old"), new Tracked("s", 9, "source"));
        copy(new Tracked("d", 11, "old"), new Tracked("s", 10, "source"));
        copy(new Indexed("d", 11, "old"), new Tracked("s", 10, "source"));
        copy(new Tracked("d", 11, "old"), new Indexed("s", 10, "source"));
        copy(new Indexed("d", 11, "old"), new Indexed("s", 10, "source"));
        replace(new Tracked("x", 10, "old"));
        replace(new Tracked("x", 11, "old"));
        replace(new Indexed("x", 11, "old"));

        Tracked small = new Tracked("d", 2, "old");
        try {
            copy(small, new Tracked("s", 3, "source"));
        } catch (IndexOutOfBoundsException failure) {
            show("too small", failure.getMessage() + ":" + small.values);
        }

        Tracked failing = new Tracked("d", 4, "old");
        failing.failAt = 2;
        try {
            copy(failing, new Tracked("s", 4, "source"));
        } catch (IllegalStateException failure) {
            show("partial", failure.getMessage() + ":" + failing.values);
        }

        List<Integer> overlap = new ArrayList<>(Arrays.asList(0, 1, 2, 3, 4, 5));
        Collections.copy(overlap.subList(1, 5), overlap.subList(0, 4));
        System.out.println("overlap|" + overlap);
        List<String> linked = new LinkedList<>();
        for (int i = 0; i < 30; i++) linked.add("old");
        Collections.fill(linked, null);
        System.out.println("linked|" + Collections.replaceAll(linked, null, "set") + "|" + linked.get(29));

        Asymmetric needle = new Asymmetric();
        List<Object> mixed = Arrays.asList(needle, null, "match", "other");
        System.out.println("asymmetric|" + Collections.replaceAll(mixed, needle, "new") + "|"
                + (mixed.get(0) == needle) + "|" + mixed.subList(1, 4) + "|" + needle.checks);

        List<String> immutable = Collections.unmodifiableList(Arrays.asList("x"));
        System.out.println("immutable missing|" + Collections.replaceAll(immutable, "missing", "y"));
        try {
            Collections.replaceAll(immutable, "x", "x");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable same|UnsupportedOperationException");
        }
        Collections.fill(Collections.emptyList(), "anything");
        Collections.copy(immutable, Collections.emptyList());

        System.out.println(Collections.class.getMethod("fill", List.class, Object.class).toGenericString());
        System.out.println(Collections.class.getMethod("copy", List.class, List.class).toGenericString());
        System.out.println(Collections.class.getMethod("replaceAll", List.class, Object.class, Object.class)
                .toGenericString());
        rotations();
    }
}

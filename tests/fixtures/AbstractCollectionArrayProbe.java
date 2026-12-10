import java.util.AbstractCollection;
import java.util.Arrays;
import java.util.Iterator;

public final class AbstractCollectionArrayProbe {
    private static class Estimated extends AbstractCollection<Object> {
        final StringBuilder trace = new StringBuilder();
        final int estimate;
        final Object[] values;
        final int failAt;

        Estimated(int estimate, int failAt, Object... values) {
            this.estimate = estimate;
            this.values = values;
            this.failAt = failAt;
        }

        public int size() {
            trace.append('s');
            return estimate;
        }

        public Iterator<Object> iterator() {
            trace.append('i');
            return new Iterator<Object>() {
                private int index;
                public boolean hasNext() {
                    trace.append('h');
                    return index < values.length;
                }
                public Object next() {
                    trace.append('n');
                    if (index == failAt) throw new IllegalStateException("iterator");
                    return values[index++];
                }
            };
        }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException error) {
            System.out.println(label + " " + error.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        Estimated fewer = new Estimated(6, -1, "a", null, "c");
        Object[] plain = fewer.toArray();
        System.out.println("fewer " + plain.getClass().getName() + " " + Arrays.toString(plain) + " " + fewer.trace);
        Estimated more = new Estimated(0, -1, "first", 2, 3, 4, 5, 6);
        System.out.println("more " + Arrays.toString(more.toArray()) + " " + more.trace);

        String[] target = {"x", "x", "x", "x", "x"};
        Estimated fallback = new Estimated(9, -1, "a", null, "c");
        String[] result = fallback.toArray(target);
        System.out.println("fallback " + (result == target) + " " + Arrays.toString(target) + " " + fallback.trace);
        Estimated small = new Estimated(9, -1, "a", "b", "c");
        String[] shorter = {"x"};
        String[] resized = small.toArray(shorter);
        System.out.println("short " + (resized == shorter) + " " + resized.getClass().getName() + " "
                + Arrays.toString(resized) + " " + Arrays.toString(shorter));
        String[] prefix = {"old", "old"};
        Estimated growing = new Estimated(1, -1, "a", "b", null, "d", "e", "f");
        String[] grown = growing.toArray(prefix);
        System.out.println("grown " + grown.getClass().getName() + " " + Arrays.toString(grown)
                + " " + Arrays.toString(prefix) + " " + growing.trace);

        Estimated mixed = new Estimated(1, -1, "first", 2, "unreached");
        String[] partial = {"old", "old", "old", "old"};
        outcome("typed store", () -> mixed.toArray(partial));
        System.out.println("typed state " + Arrays.toString(partial) + " " + mixed.trace);
        Estimated failing = new Estimated(3, 1, "first", "throws", "unreached");
        String[] interrupted = {"old", "old", "old"};
        outcome("iterator throws", () -> failing.toArray(interrupted));
        System.out.println("iterator state " + Arrays.toString(interrupted) + " " + failing.trace);

        Estimated exact = new Estimated(2, -1, "left", "right");
        String[] exactTarget = new String[2];
        System.out.println("exact " + (exact.toArray(exactTarget) == exactTarget) + " " + exact.trace);
        Estimated negative = new Estimated(-3, -1, "present");
        outcome("negative size", () -> negative.toArray());
        System.out.println("negative typed " + Arrays.toString(negative.toArray(new String[0])) + " " + negative.trace);
        Estimated nil = new Estimated(0, -1);
        outcome("null array", () -> nil.toArray((String[]) null));
        System.out.println("null trace " + nil.trace);
    }
}

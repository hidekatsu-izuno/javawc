import java.util.AbstractCollection;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.Iterator;

public class CollectionsUtilityProbe {
    private static final class IteratorOnly extends AbstractCollection<Object> {
        private final Object[] values;
        int iterators;

        IteratorOnly(Object... values) {
            this.values = values;
        }

        @Override
        public Iterator<Object> iterator() {
            iterators++;
            return Arrays.asList(values).iterator();
        }

        @Override
        public int size() {
            throw new AssertionError("only iterator() is needed");
        }
    }

    private static final class Needle {
        private final Object marker;
        int comparisons;

        Needle(Object marker) {
            this.marker = marker;
        }

        @Override
        public boolean equals(Object value) {
            comparisons++;
            return value == marker || value == null;
        }
    }

    private static final class ThrowingEnumeration implements Enumeration<String> {
        int hasMoreCalls;
        int nextCalls;

        public boolean hasMoreElements() {
            hasMoreCalls++;
            return true;
        }

        public String nextElement() {
            if (++nextCalls == 1) {
                return "first";
            }
            throw new IllegalStateException("enumeration failure");
        }
    }

    public static void main(String[] args) {
        Object marker = new Object();
        Needle needle = new Needle(marker);
        IteratorOnly values = new IteratorOnly(needle, marker, null, marker);
        System.out.println(Collections.frequency(values, needle) + " " + needle.comparisons);
        System.out.println(Collections.frequency(values, null) + " " + values.iterators);
        System.out.println(Collections.frequency(Collections.emptyList(), "empty"));

        Enumeration<Object> enumeration = Collections.enumeration(values);
        System.out.println(enumeration.getClass().getName() + " " + values.iterators);
        System.out.println(enumeration.hasMoreElements() + " " + (enumeration.nextElement() == needle));
        ArrayList<Object> rest = Collections.list(enumeration);
        System.out.println(rest.getClass().getName() + " " + rest.size() + " "
                + (rest.get(0) == marker && rest.get(1) == null && rest.get(2) == marker));
        System.out.println(rest.add("writable") + " " + rest.get(3) + " " + enumeration.hasMoreElements());
        printFailure(enumeration::nextElement);
        System.out.println(Collections.list(Collections.emptyEnumeration()).size());

        ArrayList<String> mutable = new ArrayList<>();
        mutable.add("before");
        Enumeration<String> stale = Collections.enumeration(mutable);
        mutable.add("after");
        printFailure(stale::nextElement);

        ThrowingEnumeration throwing = new ThrowingEnumeration();
        printFailure(() -> Collections.list(throwing));
        System.out.println(throwing.hasMoreCalls + " " + throwing.nextCalls);
        printFailure(() -> Collections.frequency(null, null));
        printFailure(() -> Collections.enumeration(null));
        printFailure(() -> Collections.list(null));
    }

    private static void printFailure(Runnable action) {
        try {
            action.run();
            throw new AssertionError("expected exception");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName());
        }
    }
}

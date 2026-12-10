import java.util.AbstractCollection;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class CollectionsExtremaProbe {
    private static final class Ranked implements Comparable<Ranked> {
        final int rank;
        final String label;

        Ranked(int rank, String label) {
            this.rank = rank;
            this.label = label;
        }

        @Override
        public int compareTo(Ranked other) {
            return Integer.compare(rank, other.rank);
        }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        Ranked bottom = new Ranked(1, "low-first");
        Ranked top = new Ranked(4, "high-first");
        Collection<Ranked> ranks = Arrays.asList(top, bottom, new Ranked(1, "low-second"),
                                                  new Ranked(4, "high-second"));
        System.out.println(Collections.min(ranks).label + ":" + Collections.max(ranks).label);
        System.out.println((Collections.min(ranks, null) == bottom) + ":" +
                           (Collections.max(ranks, null) == top));
        Collection<Integer> integers = new AbstractCollection<Integer>() {
            @Override
            public Iterator<Integer> iterator() {
                return Arrays.asList(3, 1, 2).iterator();
            }

            @Override
            public int size() {
                throw new AssertionError("size should not be used to find an extremum");
            }
        };
        StringBuilder pairs = new StringBuilder();
        Comparator<Integer> reverse = (left, right) -> {
            pairs.append(left).append('/').append(right).append(' ');
            return left < right ? Integer.MAX_VALUE : left.equals(right) ? 0 : Integer.MIN_VALUE;
        };
        int least = Collections.min(integers, reverse);
        int greatest = Collections.max(integers, reverse);
        System.out.println(least + ":" + greatest + ":" + pairs);
        Comparator<Integer> nullFirst = Comparator.nullsFirst(Comparator.naturalOrder());
        System.out.println(Collections.min(Arrays.asList(3, null, 7), nullFirst) + ":" +
                           Collections.max(Arrays.asList(3, null, 7), nullFirst));
        System.out.println(Collections.min(Collections.<Integer>singletonList(null)));
        try {
            Collections.max(Collections.<Integer>emptyList(), reverse);
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        try {
            Collections.min(Arrays.asList(3, null));
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        Object single = new Object();
        System.out.println(Collections.max((Collection) Collections.singletonList(single)) == single);
        try {
            Collections.max((Collection) Arrays.asList(1, single));
        } catch (ClassCastException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        IllegalStateException failure = new IllegalStateException("comparison");
        try {
            Collections.max(integers, (left, right) -> { throw failure; });
        } catch (IllegalStateException actual) {
            System.out.println(actual == failure);
        }
    }
}

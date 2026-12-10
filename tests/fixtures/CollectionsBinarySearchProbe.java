import java.lang.reflect.Method;
import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;

public final class CollectionsBinarySearchProbe {
    private static class Numbers extends AbstractList<Integer> {
        final int length;
        int sizes, reads, cursors, forward, backward;

        Numbers(int length) {
            this.length = length;
        }

        @Override public int size() {
            sizes++;
            return length;
        }

        @Override public Integer get(int index) {
            reads++;
            return index * 2;
        }

        @Override public ListIterator<Integer> listIterator(int index) {
            cursors++;
            return new ListIterator<Integer>() {
                int position = index;

                @Override public boolean hasNext() { return position < length; }
                @Override public Integer next() { forward++; return 2 * position++; }
                @Override public boolean hasPrevious() { return position > 0; }
                @Override public Integer previous() { backward++; return 2 * --position; }
                @Override public int nextIndex() { return position; }
                @Override public int previousIndex() { return position - 1; }
                @Override public void set(Integer ignored) { throw new UnsupportedOperationException(); }
                @Override public void add(Integer ignored) { throw new UnsupportedOperationException(); }
                @Override public void remove() { throw new UnsupportedOperationException(); }
            };
        }

        void show(int result) {
            System.out.println(result + ":" + sizes + ":" + reads + ":" + cursors + ":"
                    + forward + ":" + backward);
        }
    }

    private static final class IndexedNumbers extends Numbers implements RandomAccess {
        IndexedNumbers(int length) { super(length); }
    }

    public static void main(String[] args) throws Exception {
        List<Integer> list = new ArrayList<>(Arrays.asList(1, 3, 4, 4, 4, 7));
        for (int key : new int[] {0, 1, 2, 4, 5, 7, 8}) {
            System.out.println(key + ":" + Collections.binarySearch(list, key) + ":"
                    + Collections.binarySearch(list, key, null));
        }
        List<Integer> withNull = Arrays.asList(null, 1, 2);
        System.out.println(Collections.binarySearch(withNull, null,
                Comparator.nullsFirst(Comparator.naturalOrder())));
        System.out.println(Collections.binarySearch(Arrays.asList(10, 9, 7, 4, 2), 7,
                (Integer left, Integer right) -> {
                    System.out.println("compare " + left + " " + right);
                    return Integer.compare(right, left);
                }));
        for (Numbers numbers : new Numbers[] {
                new Numbers(4999), new Numbers(5000), new IndexedNumbers(5000), new Numbers(0)
        }) {
            numbers.show(Collections.binarySearch(numbers, 501));
        }
        for (Class<?>[] parameters : new Class<?>[][] {
                {List.class, Object.class}, {List.class, Object.class, Comparator.class}
        }) {
            Method method = Collections.class.getDeclaredMethod("binarySearch", parameters);
            System.out.println(method.toGenericString());
        }
    }
}

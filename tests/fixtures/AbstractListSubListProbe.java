import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.ListIterator;
import java.util.RandomAccess;

public final class AbstractListSubListProbe {
    private static final class Tracked extends AbstractList<String> implements RandomAccess {
        final ArrayList<String> data = new ArrayList<>();
        int rangeCalls;

        @Override public int size() { return data.size(); }
        @Override public String get(int index) { return data.get(index); }
        @Override public String set(int index, String value) { return data.set(index, value); }
        @Override public void add(int index, String value) {
            data.add(index, value);
            modCount++;
        }
        @Override public String remove(int index) {
            String value = data.remove(index);
            modCount++;
            return value;
        }
        @Override protected void removeRange(int start, int end) {
            rangeCalls++;
            super.removeRange(start, end);
        }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException failure) {
            System.out.println(label + " " + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        Tracked root = new Tracked();
        root.addAll(Arrays.asList("a", "b", "c", "b", "e", "f"));
        List<String> view = root.subList(1, 5);
        List<String> nested = view.subList(1, 3);
        List<String> sibling = view.subList(0, 1);
        System.out.println("views " + view + " " + nested + " " + (view instanceof RandomAccess)
                + " " + (nested instanceof RandomAccess));
        root.set(2, "C");
        nested.set(1, "B");
        System.out.println("set " + root + " " + nested);
        nested.addAll(1, Arrays.asList("x", "x"));
        System.out.println("add " + root + " " + view + " " + nested
                + " indices " + nested.indexOf("x") + " " + nested.lastIndexOf("x"));
        outcome("stale sibling", () -> sibling.size());
        System.out.println("stale empty add " + sibling.addAll(Collections.emptyList()));
        ListIterator<String> iterator = nested.listIterator(1);
        System.out.println("iterator " + iterator.nextIndex() + " " + iterator.previousIndex()
                + " " + iterator.next() + " " + iterator.nextIndex());
        iterator.remove();
        iterator.add("y");
        System.out.println("iterator edits " + root + " " + nested + " " + iterator.previous());
        String[] oversized = {"old", "old", "old", "old", "old", "tail"};
        System.out.println("typed " + (nested.toArray(oversized) == oversized)
                + " " + Arrays.toString(oversized));
        outcome("typed mismatch", () -> nested.toArray(new Integer[0]));
        nested.clear();
        System.out.println("clear " + root + " " + view + " " + nested + " calls " + root.rangeCalls);
        root.clear();
        System.out.println("root clear " + root + " calls " + root.rangeCalls);
        outcome("stale parent", () -> view.size());

        List<String> fixed = Arrays.asList("first", "second", "third");
        List<String> fixedRange = fixed.subList(1, 3);
        fixedRange.set(0, "changed");
        System.out.println("fixed " + fixed + " " + Arrays.toString(fixedRange.toArray(new String[0])));
        outcome("fixed add", () -> fixedRange.add("extra"));
        outcome("fixed remove", () -> fixedRange.remove(0));
        outcome("range bounds", () -> fixed.subList(2, 1));
    }
}

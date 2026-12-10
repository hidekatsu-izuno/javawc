import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.Spliterator;

public final class ArrayListSpliteratorProbe {
    private static final class Marker extends RuntimeException {}

    private static final class PrivateStorage extends ArrayList<String> {
        @Override public int size() { throw new Marker(); }
        @Override public Iterator<String> iterator() { throw new Marker(); }
    }

    private static void outcome(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException error) {
            System.out.println(label + " " + error.getClass().getSimpleName());
        }
    }

    private static <T> List<T> drain(Spliterator<T> iterator) {
        List<T> result = new ArrayList<>();
        iterator.forEachRemaining(result::add);
        return result;
    }

    public static void main(String[] args) {
        ArrayList<String> root = new ArrayList<>(Arrays.asList("a", "b", null, "d"));
        Spliterator<String> late = root.spliterator();
        System.out.println("root type " + late.getClass().getName());
        System.out.println("flags " + late.characteristics() + " "
                + late.hasCharacteristics(Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED)
                + " " + late.hasCharacteristics(Spliterator.NONNULL));
        outcome("comparator", () -> late.getComparator());
        root.add("e");
        System.out.println("late size " + late.getExactSizeIfKnown());
        Spliterator<String> first = late.trySplit();
        root.set(0, "A");
        System.out.println("halves " + first.estimateSize() + " " + late.estimateSize());
        System.out.println("contents " + drain(first) + " " + drain(late));
        System.out.println("exhausted " + late.estimateSize() + " " + late.trySplit());

        Spliterator<String> unboundBulk = root.spliterator();
        System.out.println("bulk " + drain(unboundBulk));
        root.add("f");
        System.out.println("bulk rebound " + unboundBulk.estimateSize() + " " + drain(unboundBulk));
        Spliterator<String> unboundNull = root.spliterator();
        outcome("null action", () -> unboundNull.tryAdvance(null));
        root.add("g");
        System.out.println("null remains unbound " + unboundNull.estimateSize());

        Spliterator<String> bound = root.spliterator();
        System.out.println("bound size " + bound.estimateSize());
        root.add("h");
        Spliterator<String> stalePrefix = bound.trySplit();
        List<String> prefixActions = new ArrayList<>();
        outcome("stale prefix", () -> stalePrefix.tryAdvance(prefixActions::add));
        List<String> suffixActions = new ArrayList<>();
        outcome("stale suffix", () -> bound.forEachRemaining(suffixActions::add));
        System.out.println("stale actions " + prefixActions + " " + suffixActions);

        List<Integer> reentrant = new ArrayList<>(Arrays.asList(1, 2, 3));
        Spliterator<Integer> reentrantBulk = reentrant.spliterator();
        List<Integer> callbacks = new ArrayList<>();
        outcome("bulk callback change", () -> reentrantBulk.forEachRemaining(value -> {
            callbacks.add(value);
            if (value == 1) reentrant.add(4);
        }));
        System.out.println("bulk callback values " + callbacks);
        Spliterator<Integer> thrown = reentrant.spliterator();
        outcome("bulk callback failure", () -> thrown.forEachRemaining(value -> { throw new Marker(); }));
        System.out.println("bulk after failure " + thrown.estimateSize());

        List<Integer> rangedRoot = new ArrayList<>(Arrays.asList(10, 11, 12, 13, 14, 15, 16));
        List<Integer> outer = rangedRoot.subList(1, 6);
        List<Integer> view = outer.subList(1, 4);
        Spliterator<Integer> viewSplit = view.spliterator();
        view.add(1, 99);
        Spliterator<Integer> viewFirst = viewSplit.trySplit();
        System.out.println("view types " + viewSplit.getClass().getName() + " " + viewFirst.getClass().getName());
        System.out.println("view sizes " + viewFirst.estimateSize() + " " + viewSplit.estimateSize());
        List<Integer> viewLeft = new ArrayList<>();
        List<Integer> viewRight = new ArrayList<>();
        outcome("view prefix traversal", () -> viewFirst.forEachRemaining(viewLeft::add));
        outcome("view suffix traversal", () -> viewSplit.forEachRemaining(viewRight::add));
        System.out.println("view values " + viewLeft + " " + viewRight);

        Spliterator<Integer> stale = view.spliterator();
        rangedRoot.add(17);
        outcome("stale factory", () -> view.spliterator());
        System.out.println("stale estimate " + stale.estimateSize());
        outcome("stale traversal", () -> stale.tryAdvance(value -> System.out.println("stale element " + value)));

        ArrayList<String> trimmed = new ArrayList<>(Arrays.asList("a", "b", "c"));
        Spliterator<String> trimBulk = trimmed.spliterator();
        Spliterator<String> trimSingle = trimmed.spliterator();
        trimBulk.estimateSize();
        trimSingle.estimateSize();
        trimmed.clear();
        trimmed.trimToSize();
        outcome("trim bulk", () -> trimBulk.forEachRemaining(System.out::println));
        outcome("trim single", () -> trimSingle.tryAdvance(System.out::println));
        System.out.println("empty " + drain(trimmed.spliterator()));

        PrivateStorage subclass = new PrivateStorage();
        subclass.add("first");
        subclass.add("second");
        System.out.println("subclass " + drain(subclass.spliterator()));
    }
}

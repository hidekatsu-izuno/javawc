import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.NavigableSet;
import java.util.Spliterator;
import java.util.TreeSet;
import java.util.stream.Collectors;

public class TreeSetSpliteratorProbe {
    private static TreeSet<Integer> numbers(int size) {
        TreeSet<Integer> set = new TreeSet<>();
        for (int value = 0; value < size; value++) {
            set.add(value);
        }
        return set;
    }

    private static String failure(Runnable action) {
        try {
            action.run();
            return "none";
        } catch (RuntimeException e) {
            return e.getClass().getSimpleName();
        }
    }

    private static void describe(String label, NavigableSet<Integer> view) {
        Spliterator<Integer> traversal = view.spliterator();
        List<Integer> values = new ArrayList<>();
        String order = failure(() -> {
            if (traversal.getComparator() != view.comparator()) {
                throw new AssertionError("comparator identity changed");
            }
        });
        long estimate = traversal.estimateSize();
        int characteristics = traversal.characteristics();
        boolean mixed = traversal instanceof Iterator;
        Spliterator<Integer> prefix = traversal.trySplit();
        if (prefix != null) {
            prefix.forEachRemaining(values::add);
        }
        traversal.forEachRemaining(values::add);
        System.out.println(label + " " + characteristics + " " + estimate + " " + order + " "
                + mixed + " " + (prefix != null) + " " + values);
    }

    private static void consumePartitions(Spliterator<Integer> traversal, List<Integer> values) {
        Spliterator<Integer> prefix = traversal.trySplit();
        if (prefix == null) {
            traversal.forEachRemaining(values::add);
        } else {
            consumePartitions(prefix, values);
            consumePartitions(traversal, values);
        }
    }

    private static boolean matchesAll(NavigableSet<Integer> set) {
        List<Integer> values = new ArrayList<>();
        consumePartitions(set.spliterator(), values);
        return values.equals(new ArrayList<>(set));
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws ReflectiveOperationException {
        TreeSet<Integer> values = numbers(9);
        System.out.println("declaration " + (TreeSet.class.getDeclaredMethod("spliterator").getReturnType()
                == Spliterator.class));
        describe("whole", values);
        describe("descending", values.descendingSet());
        describe("double reverse", values.descendingSet().descendingSet());
        describe("triple reverse", values.descendingSet().descendingSet().descendingSet());
        describe("bounded", values.subSet(1, true, 7, false));
        describe("reverse bounded", values.subSet(1, false, 7, true).descendingSet());
        describe("single", values.subSet(2, true, 2, true));
        describe("empty bounds", values.subSet(2, false, 2, false));

        Spliterator<Integer> remainder = values.spliterator();
        long original = remainder.estimateSize();
        Spliterator<Integer> left = remainder.trySplit();
        System.out.println("estimate after split " + original + " " + left.estimateSize() + " "
                + remainder.estimateSize() + " " + left.characteristics() + " " + remainder.characteristics());
        List<Integer> first = new ArrayList<>();
        remainder.tryAdvance(first::add);
        System.out.println("estimate after advance " + remainder.estimateSize() + " " + first.size());

        TreeSet<Integer> late = numbers(5);
        Spliterator<Integer> deferred = late.spliterator();
        late.add(5);
        int flags = deferred.characteristics();
        late.add(6);
        System.out.println("late " + flags + " " + deferred.getExactSizeIfKnown());
        List<Integer> delivered = new ArrayList<>();
        late.add(7);
        System.out.println("bound change " + failure(() -> deferred.tryAdvance(delivered::add)) + " " + delivered);

        Spliterator<Integer> range = late.headSet(4, false).spliterator();
        Iterator<Integer> cursor = (Iterator<Integer>) range;
        range.tryAdvance(delivered::add);
        cursor.remove();
        range.forEachRemaining(delivered::add);
        System.out.println("shared cursor " + late.contains(0) + " " + delivered);
        range = late.headSet(4, false).spliterator();
        Spliterator<Integer> eager = range;
        late.add(8);
        delivered.clear();
        System.out.println("range change " + failure(() -> eager.tryAdvance(delivered::add)) + " " + delivered.size());

        Spliterator<Integer> empty = numbers(0).spliterator();
        Spliterator<Integer> emptyRange = values.headSet(-1, false).spliterator();
        System.out.println("null action " + failure(() -> empty.tryAdvance(null)) + " "
                + failure(() -> emptyRange.tryAdvance(null)) + " " + emptyRange.tryAdvance(null));
        Spliterator<Integer> fullThrowing = values.spliterator();
        Spliterator<Integer> rangeThrowing = values.tailSet(0, true).spliterator();
        System.out.println("throws " + failure(() -> fullThrowing.forEachRemaining(v -> {
            throw new IllegalArgumentException();
        })) + " " + failure(() -> rangeThrowing.forEachRemaining(v -> {
            throw new IllegalArgumentException();
        })));
        delivered.clear();
        System.out.println("after throwing " + fullThrowing.tryAdvance(delivered::add)
                + " " + rangeThrowing.tryAdvance(delivered::add) + " " + delivered);

        Comparator<Integer> order = (a, b) -> {
            if (a == null) return b == null ? 0 : -1;
            if (b == null) return 1;
            return b.compareTo(a);
        };
        TreeSet<Integer> nullable = new TreeSet<>(order);
        nullable.addAll(Arrays.asList(3, null, 5, 6, 1, 2, 4));
        describe("custom", nullable);
        describe("custom bounds", nullable.headSet(3, true));
        System.out.println("custom partitions " + matchesAll(nullable) + " " + matchesAll(nullable.descendingSet()));
        System.out.println("stream " + nullable.stream().collect(Collectors.toList()));

        boolean partitions = true;
        for (int gap = 0; gap < 12; gap++) {
            TreeSet<Integer> set = new TreeSet<>();
            for (int i = 0; i < 128; i++) {
                set.add(((21 + 2 * gap) * i) & 127);
            }
            for (int i = gap; i < 128; i += 13) {
                set.remove(i);
            }
            partitions &= matchesAll(set) && matchesAll(set.descendingSet());
            Spliterator<Integer> partial = set.descendingSet().spliterator();
            List<Integer> consumed = new ArrayList<>();
            for (int i = 0; i < gap * 3; i++) {
                partial.tryAdvance(consumed::add);
            }
            consumePartitions(partial, consumed);
            partitions &= consumed.equals(new ArrayList<>(set.descendingSet()));
        }
        System.out.println("partitions " + partitions);
    }
}

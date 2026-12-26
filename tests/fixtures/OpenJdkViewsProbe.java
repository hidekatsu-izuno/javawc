import java.util.*;

public class OpenJdkViewsProbe {
    static int failures;

    static void check(int id, boolean ok) {
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }

    static boolean rejects(Runnable action) {
        try {
            action.run();
            return false;
        } catch (UnsupportedOperationException expected) {
            return true;
        }
    }

    public static void main(String[] args) {
        SortedMap<Integer, String> sorted = Collections.checkedSortedMap(
                new TreeMap<Integer, String>(), Integer.class, String.class);
        sorted.put(1, "one");
        sorted.put(2, "two");
        SortedMap<Integer, String> map = sorted.reversed();
        boolean ordered = true;
        for (Collection<?> view : List.<Collection<?>>of(map.keySet(), map.entrySet(), map.values(),
                map.sequencedKeySet(), map.sequencedEntrySet(), map.sequencedValues())) {
            ordered &= view.spliterator().hasCharacteristics(Spliterator.ORDERED);
        }
        check(8400249, ordered && map.keySet().iterator().next() == 2);
        LinkedHashSet<String> set = new LinkedHashSet<>(List.of("a", "b"));
        check(8399750, set.reversed().spliterator().hasCharacteristics(Spliterator.ORDERED)
                && set.reversed().parallelStream().findFirst().get().equals("b"));
        List<Integer> reversed = List.of(1, 2, 3).reversed();
        check(8380952, reversed.subList(0, 2) instanceof RandomAccess);
        check(8383625, rejects(() -> reversed.remove(Integer.valueOf(9)))
                && rejects(() -> reversed.addAll(List.of())));
        Map<Integer,Integer> empty = Map.of();
        check(8328821, rejects(() -> empty.entrySet().clear())
                && rejects(() -> empty.values().clear()) && rejects(() -> empty.keySet().clear()));
        if (failures != 0) throw new AssertionError(failures);
    }
}

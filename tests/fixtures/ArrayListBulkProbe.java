import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.List;
import java.util.ListIterator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class ArrayListBulkProbe {
    private static final class Marker extends RuntimeException {}

    private static final class PrivateStorage extends ArrayList<Integer> {
        @Override
        public Iterator<Integer> iterator() { throw new Marker(); }

        @Override
        public ListIterator<Integer> listIterator() { throw new Marker(); }

        @Override
        public Object[] toArray() { throw new Marker(); }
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
        ArrayList<Integer> root = new ArrayList<>(Arrays.asList(4, 1, 3, 2));
        List<Integer> view = root.subList(1, 4);
        Iterator<Integer> old = root.iterator();
        root.sort(null);
        System.out.println("sort " + root);
        outcome("sort iterator", () -> old.next());
        outcome("sort view", () -> view.size());

        List<Integer> beforeReplace = root.subList(0, 2);
        Iterator<Integer> beforeReplaceIterator = root.iterator();
        root.replaceAll(i -> i * 10);
        System.out.println("replace " + root);
        outcome("replace iterator", () -> beforeReplaceIterator.next());
        outcome("replace view", () -> beforeReplace.size());

        Iterator<Integer> beforeThrow = root.iterator();
        outcome("replace exception", () -> root.replaceAll(i -> {
            if (i == 30) throw new Marker();
            return i + 1;
        }));
        System.out.println("replace partial " + root + " first " + beforeThrow.next());

        ArrayList<Integer> sameStorage = new ArrayList<>(8);
        sameStorage.addAll(Arrays.asList(1, 2, 3));
        outcome("replace callback modifies", () -> sameStorage.replaceAll(i -> {
            sameStorage.add(4);
            return i + 10;
        }));
        System.out.println("replace callback same storage " + sameStorage);
        ArrayList<Integer> grownStorage = new ArrayList<>(Arrays.asList(1, 2));
        outcome("replace callback grows", () -> grownStorage.replaceAll(i -> {
            grownStorage.add(3);
            return i + 10;
        }));
        System.out.println("replace callback old storage " + grownStorage);

        ArrayList<Integer> mutateSort = new ArrayList<>(8);
        mutateSort.addAll(Arrays.asList(2, 1));
        outcome("sort callback modifies", () -> mutateSort.sort((a, b) -> {
            mutateSort.add(3);
            return Integer.compare(a, b);
        }));
        System.out.println("sort callback " + mutateSort);
        Iterator<Integer> afterMutation = mutateSort.iterator();
        outcome("sort exception", () -> mutateSort.sort((a, b) -> { throw new Marker(); }));
        System.out.println("sort callback failure iterator " + afterMutation.next());

        List<String> empty = new ArrayList<>();
        List<String> emptyView = empty.subList(0, 0);
        empty.sort(null);
        outcome("empty sort view", () -> emptyView.size());
        List<String> emptyReplaceView = empty.subList(0, 0);
        empty.replaceAll(s -> s);
        outcome("empty replace view", () -> emptyReplaceView.size());
        outcome("empty null operator", () -> empty.replaceAll(null));

        ArrayList<String> ranged = new ArrayList<>(Arrays.asList(
                "start", "end", "b0", "a0", "b1", "a1", "b2", "suffix"));
        List<String> outer = ranged.subList(1, 7);
        List<String> inner = outer.subList(1, 6);
        Iterator<String> rangeIterator = ranged.iterator();
        inner.sort((a, b) -> Character.compare(a.charAt(0), b.charAt(0)));
        System.out.println("stable range " + ranged);
        inner.replaceAll(s -> s + "!");
        System.out.println("replace range " + outer + " " + rangeIterator.next());
        List<String> stale = ranged.subList(2, 3);
        ranged.add("after");
        outcome("stale range replace", () -> stale.replaceAll(s -> "changed"));
        System.out.println("stale range element " + ranged.get(2));
        outcome("stale range sort", () -> stale.sort(null));

        PrivateStorage subclass = new PrivateStorage();
        subclass.add(3);
        subclass.add(1);
        outcome("subclass sort", () -> subclass.sort(null));
        outcome("subclass replace", () -> subclass.replaceAll(i -> i + 1));
        outcome("subclass forEach", () -> subclass.forEach(System.out::println));
        System.out.println("subclass storage " + subclass.get(0) + "," + subclass.get(1));

        ArrayList<Integer> traversal = new ArrayList<>(Arrays.asList(1, 2));
        outcome("last consumer modifies", () -> traversal.forEach(i -> {
            if (i == 2) traversal.remove(0);
        }));
        System.out.println("forEach callback " + traversal);

        List<Integer> defaultSort = new LinkedList<>(Arrays.asList(3, 1, 4, 2, 5));
        defaultSort.sort((a, b) -> Integer.compare(b, a));
        System.out.println("default sort " + defaultSort);
        System.out.println("stream sort " + Stream.of("c", "b", "a", "d", "e")
                .sorted().collect(Collectors.joining()));
    }
}

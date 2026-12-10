import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;

public final class ArrayListRemoveIfProbe {
    private static final class Marker extends RuntimeException {}

    private static final class TrackedList extends ArrayList<Integer> {
        int version() { return modCount; }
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
        TrackedList sample = new TrackedList();
        sample.addAll(Arrays.asList(1, null, 2, 3, 4));
        ArrayList<Integer> sizes = new ArrayList<>();
        List<Integer> staleView = sample.subList(1, 3);
        Iterator<Integer> staleIterator = sample.iterator();
        int firstVersion = sample.version();
        boolean changed = sample.removeIf(value -> {
            sizes.add(sample.size());
            return value == null || value % 2 == 0;
        });
        System.out.println("root " + changed + " " + sample + " sizes " + sizes
                + " version " + (sample.version() - firstVersion));
        outcome("root view", () -> staleView.size());
        outcome("root iterator", () -> staleIterator.next());

        List<Integer> noMatchView = sample.subList(0, 1);
        Iterator<Integer> noMatchIterator = sample.iterator();
        System.out.println("no match " + sample.removeIf(i -> false) + " "
                + noMatchView.size() + " " + noMatchIterator.next());
        outcome("null filter", () -> sample.removeIf(null));
        System.out.println("empty " + new ArrayList<Integer>().removeIf(i -> true));
        System.out.println("all " + sample.removeIf(i -> true) + " " + sample);
        sample.add(9);
        System.out.println("reuse " + sample);

        ArrayList<Integer> failing = new ArrayList<>(Arrays.asList(10, 20, 30, 40));
        List<Integer> failingView = failing.subList(0, 4);
        Iterator<Integer> failingIterator = failing.iterator();
        outcome("root filter error", () -> failing.removeIf(value -> {
            if (value == 30) throw new Marker();
            return value == 10;
        }));
        System.out.println("root failure state " + failing + " " + failingView
                + " " + failingIterator.next());
        outcome("view filter error", () -> failingView.removeIf(value -> {
            if (value == 30) throw new Marker();
            return value == 10;
        }));
        System.out.println("view failure state " + failing + " " + failingView);

        ArrayList<Integer> reentrant = new ArrayList<>(Arrays.asList(1, 2, 3));
        ArrayList<Integer> seen = new ArrayList<>();
        outcome("reentrant filter", () -> reentrant.removeIf(value -> {
            seen.add(value);
            if (value == 1) reentrant.add(4);
            return value % 2 != 0;
        }));
        System.out.println("reentrant state " + reentrant + " visits " + seen);

        ArrayList<Integer> replaced = new ArrayList<>(Arrays.asList(1, 2, 3));
        System.out.println("reentrant set " + replaced.removeIf(value -> {
            if (value == 1) replaced.set(1, 24);
            return value % 2 != 0;
        }) + " " + replaced);

        ArrayList<Integer> ranged = new ArrayList<>(Arrays.asList(0, 1, 2, 3, 4, 5, 6));
        List<Integer> parent = ranged.subList(1, 6);
        List<Integer> inner = parent.subList(1, 4);
        List<Integer> sibling = parent.subList(0, 1);
        ArrayList<Integer> visitSizes = new ArrayList<>();
        System.out.println("range changed " + inner.removeIf(value -> {
            visitSizes.add(inner.size());
            return value % 2 == 0;
        }));
        System.out.println("range state " + ranged + " " + parent + " " + inner
                + " sizes " + visitSizes);
        outcome("range sibling", () -> sibling.size());
        List<Integer> stale = parent.subList(0, 1);
        ranged.add(7);
        outcome("stale null filter", () -> stale.removeIf(null));

        ArrayList<Integer> wide = new ArrayList<>();
        for (int i = 0; i < 165; i++) wide.add(i);
        List<Integer> wideView = wide.subList(4, 160);
        wideView.removeIf(i -> i == 6 || i == 69 || i == 70 || i == 133 || i == 134
                || i == 159);
        long checksum = 0;
        for (int i = 0; i < wide.size(); i++) checksum += (long) (i + 1) * wide.get(i);
        System.out.println("bit boundaries " + wide.size() + " " + wideView.size()
                + " " + wideView.get(wideView.size() - 1) + " " + checksum);
    }
}

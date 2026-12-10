import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.ListIterator;
import java.util.Spliterator;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.stream.Stream;

public class CopyOnWriteArrayListProbe {
    private static class DerivedList extends CopyOnWriteArrayList<String> {
        final String label = "subclass";
    }

    private static class CallbackSource extends ArrayList<String> {
        private final CopyOnWriteArrayList<String> destination;

        CallbackSource(CopyOnWriteArrayList<String> destination) {
            this.destination = destination;
            add("from-batch");
        }

        @Override
        public Object[] toArray() {
            runWriter(() -> destination.add("from-thread"));
            return super.toArray();
        }
    }

    private static class CallbackKey {
        private final Runnable callback;
        private boolean invoked;

        CallbackKey(Runnable callback) {
            this.callback = callback;
        }

        @Override
        public boolean equals(Object value) {
            if (!invoked) {
                invoked = true;
                runWriter(callback);
            }
            return "equal".equals(value);
        }

        @Override
        public int hashCode() {
            return "equal".hashCode();
        }
    }

    private static void runWriter(Runnable action) {
        Thread writer = new Thread(action);
        writer.start();
        try {
            writer.join();
        } catch (InterruptedException failure) {
            throw new AssertionError(failure);
        }
    }

    private static void output(String key, Object value) {
        System.out.println(key + "=" + value);
    }

    private static void error(String key, Runnable action) {
        try {
            action.run();
            output(key, "returned");
        } catch (RuntimeException failure) {
            output(key, failure.getClass().getSimpleName() + "/" + failure.getMessage());
        }
    }

    private static List<String> drain(Iterator<String> cursor) {
        List<String> values = new ArrayList<>();
        while (cursor.hasNext()) {
            values.add(cursor.next());
        }
        return values;
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] arguments) {
        String[] original = {"first", null, "last"};
        CopyOnWriteArrayList<String> list = new CopyOnWriteArrayList<>(original);
        original[0] = "changed";
        Iterator<String> before = list.iterator();
        ListIterator<String> afterFirst = list.listIterator(1);
        Spliterator<String> split = list.spliterator();
        Stream<String> stream = list.stream();
        output("replacement", list.set(0, "updated"));
        list.add(1, "middle");
        output("absent", list.addIfAbsent(null) + "/" + list.addIfAbsent("extra"));
        output("old", drain(before));
        output("cursor", afterFirst.nextIndex() + "/" + afterFirst.previousIndex() + "/" + afterFirst.previous());
        output("cursorAgain", drain(afterFirst));
        error("iteratorWrite", afterFirst::remove);
        error("iteratorExhausted", afterFirst::next);
        ListIterator<String> failingCursor = list.listIterator();
        error("iteratorCallback", () -> failingCursor.forEachRemaining(value -> {
            throw new IllegalStateException("from consumer");
        }));
        output("indexAfterError", failingCursor.nextIndex());
        output("split", split.characteristics() + "/" + split.estimateSize());
        List<String> splits = new ArrayList<>();
        split.trySplit().forEachRemaining(splits::add);
        split.forEachRemaining(splits::add);
        output("splitSnapshot", splits);
        output("streamSnapshot", stream.count());
        output("new", list);

        String identity = new String("last");
        output("identity", list.get(3) != identity && list.contains(identity));
        output("search", list.indexOf(null) + "/" + list.indexOf("last", 4) + "/" + list.lastIndexOf("last", 3));
        output("remove", list.remove(identity) + "/" + list.remove(1));
        output("batch", list.addAll(1, Arrays.asList("a", "b")));
        output("batchAbsent", list.addAllAbsent(Arrays.asList("a", "c", "c", null, "d")));
        output("afterBatch", list);

        String[] typed = new String[list.size() + 2];
        typed[typed.length - 1] = "untouched";
        output("typedSame", list.toArray(typed) == typed);
        output("typedData", Arrays.toString(typed));
        Object[] escaped = list.toArray();
        escaped[0] = "escaped";
        output("isolation", list.get(0));
        output("clone", ((CopyOnWriteArrayList<String>) list.clone()).equals(list));
        DerivedList derived = new DerivedList();
        derived.add("keeping");
        DerivedList cloned = (DerivedList) derived.clone();
        cloned.set(0, "replaced");
        output("cloneSubclass", cloned.label + "/" + derived.get(0) + "/" + cloned.get(0));
        output("construct", new CopyOnWriteArrayList<>(list).equals(list));
        output("hash", list.hashCode() == Arrays.asList(list.toArray()).hashCode());
        output("containsAll", list.containsAll(Arrays.asList("a", "d")));

        list.removeAll(Arrays.asList("b", "missing"));
        list.retainAll(Arrays.asList("a", "c", "d", null));
        list.removeIf(value -> value == null);
        list.replaceAll(String::toUpperCase);
        list.add("B");
        list.sort(null);
        output("bulk", list);
        List<String> observed = new ArrayList<>();
        list.forEach(value -> {
            observed.add(value);
            if (value.equals("A")) {
                list.add("during");
            }
        });
        output("forEachSnapshot", observed);
        output("forEachWrite", list);

        error("boundsGet", () -> list.get(-1));
        error("boundsInsert", () -> list.add(10, "x"));
        error("boundsCursor", () -> list.listIterator(10));
        error("boundsSearch", () -> list.indexOf("x", -1));
        error("boundsReverseSearch", () -> list.lastIndexOf("x", 10));
        error("bulkReentrant", () -> list.removeIf(value -> {
            if (value.equals("A")) {
                list.add("reentered");
            }
            return value.equals("B");
        }));
        output("bulkReentrantState", list);
        list.clear();
        output("empty", list.isEmpty() + "/" + list.size());

        CopyOnWriteArrayList<String> bulkDestination = new CopyOnWriteArrayList<>();
        output("sourceCallbackResult", bulkDestination.addAll(new CallbackSource(bulkDestination)));
        output("sourceCallbackState", bulkDestination);

        CopyOnWriteArrayList<Object> equalityDestination =
                new CopyOnWriteArrayList<>(Arrays.asList("base"));
        String originalEqual = new String("equal");
        output("equalityCallbackAdd", equalityDestination.addIfAbsent(
                new CallbackKey(() -> equalityDestination.add(originalEqual))));
        output("equalityCallbackRemove", equalityDestination.remove(
                new CallbackKey(() -> equalityDestination.add(0, new String("equal")))));
        output("equalityCallbackState", equalityDestination + "/" + (equalityDestination.get(1) == originalEqual));
    }
}

import java.lang.ref.Reference;
import java.util.ArrayList;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.List;
import java.util.Map;
import java.util.Spliterator;
import java.util.WeakHashMap;

public final class WeakHashMapSpliteratorProbe {
    private static final class TrackedMap extends WeakHashMap<String, String> {
        int sizeCalls;

        @Override
        public int size() {
            sizeCalls++;
            return super.size();
        }
    }

    private static final class Stop extends RuntimeException {}

    public static void main(String[] args) {
        TrackedMap map = new TrackedMap();
        map.put("alpha", "same");
        map.put("beta", "same");
        map.put("dead", "dead value");
        map.put(null, "null key");
        map.put("gamma", null);
        reference(map, "dead").clear();
        map.sizeCalls = 0;

        Spliterator<String> keys = map.keySet().spliterator();
        System.out.println("flags " + keys.characteristics() + " "
                + map.values().spliterator().characteristics() + " "
                + map.entrySet().spliterator().characteristics() + " "
                + keys.getExactSizeIfKnown());
        try {
            keys.tryAdvance(null);
        } catch (NullPointerException expected) {
            System.out.println("null action " + map.sizeCalls);
        }
        map.put("later", "late value");
        System.out.println("late size " + keys.estimateSize() + " " + map.sizeCalls);
        Spliterator<String> prefix = keys.trySplit();
        System.out.println("split sizes " + prefix.estimateSize() + " " + keys.estimateSize());
        List<String> found = new ArrayList<String>();
        prefix.forEachRemaining(key -> found.add(String.valueOf(key)));
        keys.forEachRemaining(key -> found.add(String.valueOf(key)));
        Collections.sort(found);
        System.out.println("keys " + found + " " + keys.tryAdvance(found::add));

        Spliterator<String> values = map.values().spliterator();
        found.clear();
        int before = map.sizeCalls;
        values.forEachRemaining(value -> found.add(String.valueOf(value)));
        Collections.sort(found);
        System.out.println("values " + found + " " + values.estimateSize() + " "
                + (map.sizeCalls - before));

        List<Map.Entry<String, String>> entries = new ArrayList<Map.Entry<String, String>>();
        map.entrySet().parallelStream().forEachOrdered(entries::add);
        for (Map.Entry<String, String> entry : entries) {
            if ("alpha".equals(entry.getKey())) {
                map.put("alpha", "updated");
                try {
                    entry.setValue("ignored");
                    throw new AssertionError("stream handed out a live entry");
                } catch (UnsupportedOperationException expected) {
                    System.out.println("entry " + entries.size() + " " + entry.getClass().getName()
                            + " " + entry.getValue() + " " + map.get("alpha"));
                }
            }
        }

        Spliterator<String> changed = map.keySet().spliterator();
        changed.estimateSize();
        try {
            changed.tryAdvance(key -> map.remove("beta"));
        } catch (ConcurrentModificationException expected) {
            System.out.println("single change detected");
        }
        Spliterator<String> bulk = map.keySet().spliterator();
        try {
            bulk.forEachRemaining(key -> map.remove("gamma"));
        } catch (ConcurrentModificationException expected) {
            System.out.println("bulk change detected " + bulk.tryAdvance(found::add));
        }
        Spliterator<String> stopped = map.keySet().spliterator();
        try {
            stopped.forEachRemaining(key -> { throw new Stop(); });
        } catch (Stop expected) {
            System.out.println("callback failure " + stopped.tryAdvance(found::add));
        }

        WeakHashMap<String, String> cleanup = new WeakHashMap<String, String>();
        cleanup.put("discard", "test");
        cleanup.put(null, "retained");
        Reference<?> cleared = reference(cleanup, "discard");
        Spliterator<String> afterCleanup = cleanup.values().spliterator();
        long estimate = afterCleanup.estimateSize();
        cleared.clear();
        cleared.enqueue();
        found.clear();
        int size = cleanup.size();
        afterCleanup.forEachRemaining(found::add);
        System.out.println("weak cleanup " + estimate + " " + size + " " + found);
    }

    private static Reference<?> reference(Map<String, String> map, String key) {
        for (Map.Entry<String, String> entry : map.entrySet()) {
            if (key.equals(entry.getKey())) {
                return (Reference<?>) entry;
            }
        }
        throw new AssertionError(key);
    }
}

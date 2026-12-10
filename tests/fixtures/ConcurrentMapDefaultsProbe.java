import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.Arrays;
import java.util.Iterator;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.function.BiConsumer;

public final class ConcurrentMapDefaultsProbe {
    private static class MapImpl extends AbstractMap<String, String>
            implements ConcurrentMap<String, String> {
        final ConcurrentHashMap<String, String> backing = new ConcurrentHashMap<>();
        int reads;
        int contains;
        boolean staleEntry;

        @Override public String get(Object key) {
            reads++;
            if ("exploding".equals(key)) {
                throw new IllegalArgumentException("get");
            }
            return backing.get(key);
        }

        @Override public boolean containsKey(Object key) {
            contains++;
            return backing.containsKey(key);
        }

        @Override public String put(String key, String value) {
            return backing.put(key, value);
        }

        @Override public String putIfAbsent(String key, String value) {
            return backing.putIfAbsent(key, value);
        }

        @Override public boolean remove(Object key, Object value) {
            return backing.remove(key, value);
        }

        @Override public String replace(String key, String value) {
            return backing.replace(key, value);
        }

        @Override public boolean replace(String key, String oldValue, String newValue) {
            return backing.replace(key, oldValue, newValue);
        }

        @Override public Set<Entry<String, String>> entrySet() {
            if (!staleEntry) {
                return backing.entrySet();
            }
            return new AbstractSet<Entry<String, String>>() {
                @Override public int size() {
                    return 2;
                }

                @Override public Iterator<Entry<String, String>> iterator() {
                    Entry<String, String> stale = new SimpleImmutableEntry<String, String>("stale", "miss") {
                        @Override public String getValue() {
                            throw new IllegalStateException("already removed");
                        }
                    };
                    Entry<String, String> current = new SimpleImmutableEntry<>("current", "live");
                    return Arrays.asList(stale, current).iterator();
                }
            };
        }
    }

    private static final class VisitsSelected extends MapImpl {
        int visits;

        @Override public void forEach(BiConsumer<? super String, ? super String> action) {
            visits++;
            action.accept("selected", get("selected"));
        }
    }

    private static void updateInAnotherThread(Runnable update) {
        Thread worker = new Thread(update);
        worker.start();
        try {
            worker.join();
        } catch (InterruptedException failure) {
            throw new IllegalStateException(failure);
        }
    }

    private static void compute() {
        MapImpl impl = new MapImpl();
        ConcurrentMap<String, String> map = impl;
        System.out.println("miss " + map.getOrDefault("miss", "default") + " " + impl.reads
                + " " + impl.contains);

        String result = map.computeIfAbsent("insert", key -> {
            updateInAnotherThread(() -> map.put(key, "winner"));
            return "replacement";
        });
        System.out.println("insert race " + result + " " + map.get("insert"));
        result = map.computeIfAbsent("null", key -> {
            updateInAnotherThread(() -> map.put(key, "side effect"));
            return null;
        });
        System.out.println("null result " + result + " " + map.get("null"));
        result = map.computeIfPresent("insert", (key, oldValue) -> {
            if ("winner".equals(oldValue)) {
                updateInAnotherThread(() -> map.put(key, "newer"));
                return null;
            }
            return oldValue + "!";
        });
        System.out.println("present retry " + result + " " + map.get("insert"));
        int before = impl.reads;
        result = map.compute("compute", (key, oldValue) -> {
            if (oldValue == null) {
                updateInAnotherThread(() -> map.put(key, "interference"));
                return "first";
            }
            return oldValue + "!";
        });
        System.out.println("compute witness " + result + " " + (impl.reads - before)
                + " " + map.get("compute"));
        result = map.merge("compute", "merge", (oldValue, input) -> {
            updateInAnotherThread(() -> impl.backing.remove("compute"));
            return oldValue + input;
        });
        System.out.println("merge retry " + result + " " + map.get("compute"));
        System.out.println("compute miss " + map.compute("lost", (key, oldValue) -> null)
                + " " + impl.contains);

        try {
            map.compute("exploding", null);
        } catch (RuntimeException expected) {
            System.out.println("validation order " + expected.getClass().getSimpleName());
        }
    }

    private static void traversal() {
        MapImpl stale = new MapImpl();
        stale.staleEntry = true;
        stale.forEach((key, value) -> System.out.println("valid entry " + key + "=" + value));
        try {
            stale.forEach((key, value) -> { throw new IllegalStateException("callback"); });
        } catch (IllegalStateException expected) {
            System.out.println("callback error " + expected.getMessage());
        }

        VisitsSelected map = new VisitsSelected();
        map.put("selected", "initial");
        map.put("other", "unvisited");
        ConcurrentMap<String, String> defaults = map;
        defaults.replaceAll((key, oldValue) -> {
            if ("initial".equals(oldValue)) {
                updateInAnotherThread(() -> map.put(key, "interference"));
            }
            return oldValue + "!";
        });
        System.out.println("replaceAll override " + map.visits + " " + map.get("selected")
                + " " + map.get("other"));
    }

    public static void main(String[] args) {
        compute();
        traversal();
    }
}

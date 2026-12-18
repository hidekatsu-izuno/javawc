import java.io.*;
import java.util.*;

public class PropertiesProbe {
    static final class Observed extends Properties {
        String log = "";
        Observed(Properties defaults) { super(defaults); }
        public synchronized Object put(Object key, Object value) {
            log += key + ";";
            return super.put(key, value);
        }
        void assign(Properties value) { defaults = value; }
    }
    static final class ChunkReader extends Reader {
        private final String data;
        private final boolean fail;
        private int at;
        ChunkReader(String data, boolean fail) { this.data = data; this.fail = fail; }
        public int read(char[] buf, int index, int length) throws IOException {
            if (at == data.length()) {
                if (fail) throw new IOException("source failed");
                return -1;
            }
            buf[index] = data.charAt(at++);
            return 1;
        }
        public void close() { throw new AssertionError("unexpected close"); }
    }
    static class TrackedTable extends Hashtable<String, Integer> {
        int rehashes;
        TrackedTable() { super(1); }
        protected void rehash() { rehashes++; super.rehash(); }
    }
    static class DefaultTable extends Hashtable<String, Integer> {
        public synchronized Integer get(Object key) { return null; }
        public synchronized boolean containsKey(Object key) {
            throw new AssertionError("getOrDefault invoked containsKey");
        }
    }
    static class LockCheckingList extends ArrayList<String> {
        Collection<String> wrapper;
        public boolean add(String value) {
            check(Thread.holdsLock(wrapper));
            return super.add(value);
        }
    }
    static void check(boolean truth) { if (!truth) throw new AssertionError(); }
    public static void main(String[] args) throws Exception {
        java.lang.reflect.Field field = Properties.class.getDeclaredField("defaults");
        check(field.getType() == Properties.class);
        System.out.println(java.lang.reflect.Modifier.toString(field.getModifiers()));
        Dictionary<String, Integer> legacy = new TrackedTable();
        legacy.put("abc", 1);
        legacy.put("def", 2);
        TrackedTable table = (TrackedTable) legacy;
        check(table.rehashes > 0 && table.get("abc") == 1 && legacy.size() == 2);
        table.merge("absent", null, (v, w) -> { throw new AssertionError(); });
        check(!table.containsKey("absent"));
        table.getOrDefault("absent", null);
        check(new DefaultTable().getOrDefault("absent", 42) == 42);
        check(table.entrySet().iterator().next().getClass().getSuperclass() == Object.class);
        try { table.put(null, 4); throw new AssertionError(); } catch (NullPointerException ok) {}
        try { table.entrySet().iterator().next().setValue(null); throw new AssertionError(); } catch (NullPointerException ok) {}
        Enumeration<String> names = legacy.keys();
        Iterator<String> iterator = table.keySet().iterator();
        table.put("new", 3);
        names.nextElement();
        try { iterator.next(); throw new AssertionError(); } catch (ConcurrentModificationException ok) {}
        @SuppressWarnings("unchecked") TrackedTable clone = (TrackedTable) table.clone();
        clone.put("abc", 99);
        check(table.get("abc") == 1);
        LockCheckingList guarded = new LockCheckingList();
        guarded.wrapper = Collections.synchronizedCollection(guarded);
        guarded.wrapper.add("under lock");
        check(guarded.size() == 1);
        System.out.println("table");
        Properties defaults = new Properties();
        defaults.setProperty("shared", "inherited");
        defaults.setProperty("fallback", "default");
        Observed props = new Observed(defaults);
        props.load(new ChunkReader("# hi\r\nshared=own\r\npart\\ key : 1\\\r\n \t2\r\nempty\na\\u0078=z\nshared=last", false));
        check(props.getProperty("shared").equals("last"));
        check(props.getProperty("part key").equals("12"));
        check(props.getProperty("empty").isEmpty());
        check(props.getProperty("ax").equals("z"));
        check(props.getProperty("fallback").equals("default"));
        check(props.getProperty("absent", "alternate").equals("alternate"));
        check(props.log.equals("shared;part key;empty;ax;shared;"));
        props.load(new ByteArrayInputStream(new byte[] { 'l', 'a', 't', '=', (byte) 0xc3, (byte) 0xa9 }));
        check(props.getProperty("lat").equals("\u00c3\u00a9"));
        props.put("fallback", Integer.valueOf(2));
        check(props.getProperty("fallback").equals("default"));
        Set<String> actual = props.stringPropertyNames();
        check(actual.contains("fallback") && !actual.contains("bad"));
        try { actual.add("bad"); throw new AssertionError(); } catch (UnsupportedOperationException ok) {}
        props.put(123, "other");
        check(!props.stringPropertyNames().contains("123"));
        try { props.propertyNames(); throw new AssertionError(); } catch (ClassCastException ok) {}
        props.remove(123);
        props.remove("fallback");
        Enumeration<?> all = props.propertyNames();
        boolean fallback = false;
        while (all.hasMoreElements()) { if (all.nextElement().equals("fallback")) fallback = true; }
        check(fallback);
        props.assign(null);
        check(props.getProperty("fallback") == null);
        System.out.println("load");

        Properties partial = new Properties();
        try {
            partial.load(new ChunkReader("one=before\nbad=\\u0t12\nlast=never", false));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        check(partial.getProperty("one").equals("before") && partial.getProperty("last") == null);
        try {
            partial.load(new ChunkReader("two=ok\nboundary=uncommitted\n", true));
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
        check(partial.getProperty("two").equals("ok") && partial.getProperty("boundary") == null);

        Properties stored = new Properties();
        stored.setProperty("z key", " start \t\n\u00e9\ud83d\ude00");
        stored.setProperty("a=key", "last");
        StringWriter writer = new StringWriter();
        stored.store(writer, "hi\r\n\u3042!");
        String output = writer.toString();
        check(output.startsWith("#hi\n#\\u3042!\n"));
        check(output.contains("a\\=key=last\n") && output.contains("z\\ key=\\ start \\t\\n\u00e9\ud83d\ude00\n"));
        System.out.println(output.indexOf("a\\=key") < output.indexOf("z\\ key"));
        if (args.length > 0) check(output.contains("#fixed-date\n"));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        stored.store(bytes, null);
        check(bytes.toString("ISO-8859-1").contains("\\u00E9\\uD83D\\uDE00"));
        Properties restored = new Properties();
        restored.load(new ByteArrayInputStream(bytes.toByteArray()));
        check(restored.equals(stored));
        StringWriter listing = new StringWriter();
        restored.list(new PrintWriter(listing));
        check(listing.toString().startsWith("-- listing properties --") && listing.toString().contains("a=key=last"));
        System.out.println("store");
    }
}

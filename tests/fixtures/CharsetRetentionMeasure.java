import org.apache.commons.codec.net.URLCodec;

// Form submissions using the unmodified Apache Commons Codec library.
public class CharsetRetentionMeasure {
    private static int submit(String charset, String value, int count) throws Exception {
        URLCodec codec = new URLCodec(charset);
        int hash = 0;
        for (int i = 0; i < count; i++) {
            String field = value + " &page=" + i;
            String encoded = codec.encode(field);
            if (!field.equals(codec.decode(encoded))) throw new AssertionError(charset);
            hash = 31 * hash + encoded.hashCode();
        }
        return hash;
    }

    private static void measure(String stage, String charset, String value) throws Exception {
        long start = System.nanoTime();
        int hash = submit(charset, value, 128);
        long elapsed = System.nanoTime() - start;
        Runtime runtime = Runtime.getRuntime();
        System.gc();
        long used = runtime.totalMemory() - runtime.freeMemory();
        System.out.println(stage + " " + hash + " " + used + " " + elapsed);
        System.out.flush();
        if (System.in.read() != '+') throw new AssertionError("missing acknowledgement");
    }

    public static void main(String[] args) throws Exception {
        String value = args[1];
        measure("warmup", "UTF-8", value);
        measure("baseline", "UTF-8", value);
        measure("first", args[0], value);
        measure("repeat", args[0], value);
    }
}

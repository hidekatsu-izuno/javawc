import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.charset.spi.CharsetProvider;
import java.util.Arrays;
import java.util.Iterator;
import java.util.SortedMap;

public class CharsetProviderProbe {
    static final class Custom extends Charset {
        Custom(String name) { super(name, new String[]{"X-Probe-Alias"}); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetEncoder newEncoder() { return StandardCharsets.UTF_8.newEncoder(); }
        public CharsetDecoder newDecoder() { return StandardCharsets.UTF_8.newDecoder(); }
    }

    static final Charset FIRST = new Custom("X-Probe");
    static final Charset SECOND = new Custom("x-probe");
    static int calls;
    static int nested;
    static int later;

    public static final class First extends CharsetProvider {
        public Iterator<Charset> charsets() {
            return Arrays.asList(FIRST, new Custom("utf-8")).iterator();
        }

        public Charset charsetForName(String name) {
            calls++;
            if (name.equals("X-Throw")) throw new IllegalStateException("provider error");
            if (name.equals("X-Recursive")) {
                if (Charset.isSupported("X-Nested")) throw new AssertionError("recursive lookup");
                return FIRST;
            }
            if (name.equals("X-Nested")) nested++;
            if (name.equalsIgnoreCase("X-Probe") || name.equalsIgnoreCase("X-Probe-Alias")
                    || name.equals("X invalid")) return FIRST;
            return null;
        }
    }

    public static final class Second extends CharsetProvider {
        public Iterator<Charset> charsets() {
            return Arrays.asList(SECOND, new Custom("X-Later")).iterator();
        }

        public Charset charsetForName(String name) {
            later++;
            return name.equals("X-Later") || name.equals("X-Probe") ? SECOND : null;
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("builtin " + (Charset.forName("UTF8") == StandardCharsets.UTF_8));
        System.out.println("first " + (Charset.forName("X-Probe") == FIRST));
        System.out.println("alias " + (Charset.forName("x-probe-alias") == FIRST));
        System.out.println("cached " + Charset.isSupported("X-Probe") + " " + calls + " " + later);
        System.out.println("recursive " + Charset.forName("X-Recursive") + " " + nested);
        try {
            Charset.forName("X-Throw");
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println("after " + (Charset.forName("X-Later") == SECOND));
        System.out.println("invalid " + Charset.forName("X invalid"));
        System.out.println("miss " + Charset.isSupported("X-Missing"));
        SortedMap<String, Charset> entries = Charset.availableCharsets();
        System.out.println("names " + (entries.get("x-probe") == FIRST) + " "
                + entries.get("X-Later") + " " + (entries.get("UTF-8") == StandardCharsets.UTF_8)
                + " " + entries.containsKey("X-Probe-Alias"));
        System.out.println("calls " + calls + " " + later);
        Charset custom = entries.get("X-Later");
        System.out.println("roundtrip " + custom.decode(custom.encode("café 日本")));
        byte[] text = "xcafé 日本".getBytes("X-Probe-Alias");
        System.out.println(new String(text, 1, text.length - 1, "x-probe"));
        System.out.println(new String(text, "X invalid"));
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        out.write(text);
        System.out.println(out.toString("X-Later"));
        System.out.println(out.toString("UTF8"));
        System.out.println(new String("Åä".getBytes("IBM-819"), "8859_1"));
        try {
            "test".getBytes("X-Throw");
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            "test".getBytes("X-missing");
        } catch (java.io.UnsupportedEncodingException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new String(text, "bad name");
        } catch (java.io.UnsupportedEncodingException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            out.toString("X-missing-output");
        } catch (java.io.UnsupportedEncodingException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

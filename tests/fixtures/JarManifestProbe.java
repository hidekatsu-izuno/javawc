import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import java.util.jar.Attributes;
import java.util.jar.Manifest;

public final class JarManifestProbe {
    private static final class ExposedAttributes extends Attributes {
        ExposedAttributes(int capacity) {
            super(capacity);
        }

        Map<Object, Object> backing() {
            return map;
        }
    }

    private static final class GuardedInput extends InputStream {
        private final byte[] first;
        private int reads;

        GuardedInput(String text) {
            first = text.getBytes(StandardCharsets.UTF_8);
        }

        @Override
        public int read() throws IOException {
            throw new IOException("unexpected single-byte read");
        }

        @Override
        public int read(byte[] destination, int offset, int length) throws IOException {
            if (++reads != 1) {
                throw new IOException("stream failure");
            }
            System.arraycopy(first, 0, destination, offset, first.length);
            return first.length;
        }
    }

    private static ByteArrayInputStream bytes(String string) {
        return new ByteArrayInputStream(string.getBytes(StandardCharsets.UTF_8));
    }

    private static void malformed(String title, String input) throws Exception {
        Manifest manifest = new Manifest();
        try {
            manifest.read(bytes(input));
            System.out.println(title + " ok " + manifest.getMainAttributes().size()
                    + " " + manifest.getEntries().size());
        } catch (IOException exception) {
            System.out.println(title + " " + exception.getMessage() + " "
                    + manifest.getMainAttributes().size() + " " + manifest.getEntries().size());
        }
    }

    private static void name(String text) {
        try {
            Attributes.Name name = new Attributes.Name(text);
            System.out.println("name " + name + " " + name.hashCode()
                    + " " + name.equals(new Attributes.Name(text.toLowerCase(java.util.Locale.ROOT))));
        } catch (RuntimeException exception) {
            System.out.println("name " + exception.getClass().getSimpleName() + " " + exception.getMessage());
        }
    }

    private static void rewrite(String input) throws Exception {
        Manifest manifest = new Manifest(bytes(input));
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        manifest.write(output);
        System.out.println("write " + output.toString("UTF-8").replace("\r", "<CR>").replace("\n", "<LF>"));
    }

    private static void folded() throws Exception {
        Manifest manifest = new Manifest();
        Attributes attributes = manifest.getMainAttributes();
        attributes.put(Attributes.Name.MANIFEST_VERSION, "1");
        attributes.putValue("BBB", "b");
        attributes.putValue("ZZZ", "z");
        attributes.putValue("AAA", "a");
        attributes.putValue("CCC", "c");
        attributes.putValue("WWW", "w");
        char[] longText = new char[67];
        Arrays.fill(longText, 'y');
        String value = "x" + new String(longText) + "☺" + "🙂";
        attributes.putValue("S", value);
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        manifest.write(output);
        byte[] encoded = output.toByteArray();
        ByteArrayInputStream input = new ByteArrayInputStream(encoded);
        Manifest roundtrip = new Manifest(input);
        System.out.println("fold " + foldedHeaderHash(encoded) + " " + value.equals(roundtrip.getMainAttributes().getValue("s"))
                + " " + roundtrip.equals(manifest) + " " + (roundtrip.hashCode() == manifest.hashCode())
                + " " + input.available());
    }

    private static int foldedHeaderHash(byte[] manifest) {
        int start = 0;
        for (int index = 0; index + 2 < manifest.length; index++) {
            if (manifest[index] == '\n' && manifest[index + 1] == 'S' && manifest[index + 2] == ':') {
                start = index + 1;
                break;
            }
        }
        int end = start;
        do {
            while (manifest[end++] != '\n') {
                // Scan each physical line without decoding partial UTF-8 sequences.
            }
        } while (manifest[end] == ' ');
        return Arrays.hashCode(Arrays.copyOfRange(manifest, start, end));
    }

    private static void readFailure(String text) {
        GuardedInput input = new GuardedInput(text);
        Manifest manifest = new Manifest();
        try {
            manifest.read(input);
            throw new AssertionError("expected an exception");
        } catch (IOException exception) {
            System.out.println("stream " + input.reads + " " + exception.getMessage()
                    + " " + manifest.getMainAttributes().getValue("Foo")
                    + " " + manifest.getMainAttributes().getValue("Bar"));
        }
    }

    public static void main(String[] args) throws Exception {
        name("aCcEPT-Encoding");
        name("A-b_9");
        name("Bad Name");
        name("");
        name(null);
        name("É");
        System.out.println("constants " + Attributes.Name.MAIN_CLASS + " " + Attributes.Name.CLASS_PATH
                + " " + Attributes.Name.IMPLEMENTATION_URL);
        malformed("invalid first", "Bad Line\n");
        malformed("bad separator", "Foo:bar\n");
        malformed("misplaced continuation", " Bar\n");
        malformed("invalid name", "Bad Name: value\n");
        malformed("folded invalid name", "Bad Name: value\n continued\n");
        malformed("unfinished continuation", "Foo: first\n continued");
        malformed("unterminated", "foo: bar");
        malformed("bad section", "Main: valid\r\n\r\nWrong: val\r\n");
        malformed("partial main", "Main: valid\nWrong\n");
        malformed("blank main", "\nName: foo\nAttr: value\n\n");
        malformed("empty section", "Main: valid\n\nName: foo\n\n");
        rewrite("Foo: bar\n\nName: a\nFile: x\n\n");
        rewrite("Foo: bar\nManifest-Version: 1.0\n\nName: a\nFile: x\n\n");
        rewrite("Signature-Version: 1.0\rFoo: ba\r r\r\r");
        folded();
        readFailure("Foo: prior\nBad Header\n");
        readFailure("Foo: prior\nBar: pending\n");
        Manifest malformedUtf8 = new Manifest(new ByteArrayInputStream(new byte[] {
            'F', 'o', 'o', ':', ' ', (byte) 0xed, (byte) 0xa0, (byte) 0x80, '\n'
        }));
        System.out.println("utf8 " + malformedUtf8.getMainAttributes().getValue("Foo"));

        Manifest manifest = new Manifest(bytes("Manifest-Version: 1.0\n\nName: a\nA: x\n\n"));
        manifest.read(bytes("Second: yes\n\nName: a\nB: y\n\n"));
        Manifest copy = new Manifest(manifest);
        Manifest clone = (Manifest) manifest.clone();
        System.out.println("copies " + (copy.getMainAttributes() != manifest.getMainAttributes()) + " "
                + (copy.getEntries() != manifest.getEntries()) + " " + (copy.getAttributes("a") == manifest.getAttributes("a"))
                + " " + (clone != manifest) + " " + clone.equals(manifest));
        System.out.println("read adds " + manifest.getMainAttributes().getValue("second")
                + " " + manifest.getAttributes("a").getValue("a") + " " + manifest.getAttributes("a").getValue("B"));
        Map<String, Attributes> entries = manifest.getEntries();
        manifest.clear();
        System.out.println("clear " + (manifest.getEntries() == entries) + " " + entries.isEmpty()
                + " " + manifest.getMainAttributes().isEmpty() + " " + copy.getEntries().size());

        ExposedAttributes attrs = new ExposedAttributes(16);
        attrs.putValue("Field", "first");
        System.out.println("replace " + attrs.putValue("fiEld", "second") + " " + attrs.getValue("FIELD")
                + " " + attrs.size() + " " + attrs.values().contains("second"));
        attrs.entrySet().iterator().next().setValue("third");
        Attributes copyAttributes = new Attributes(attrs);
        attrs.keySet().remove(new Attributes.Name("field"));
        attrs.putAll(copyAttributes);
        System.out.println("live " + attrs.getValue("FiElD") + " " + attrs.equals(attrs.backing())
                + " " + (attrs.hashCode() == attrs.backing().hashCode()) + " "
                + (((Attributes) attrs.clone()).getValue("Field")));
        attrs.put(null, null);
        System.out.println("null mapping " + attrs.containsKey(null) + " " + attrs.getValue((Attributes.Name) null));
        try {
            attrs.putAll(new HashMap<Attributes.Name, String>());
        } catch (ClassCastException expected) {
            System.out.println("putAll " + expected.getClass().getSimpleName() + " " + expected.getMessage());
        }
    }
}

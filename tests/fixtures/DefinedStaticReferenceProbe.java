import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.util.ArrayDeque;
import java.util.LinkedList;

public class DefinedStaticReferenceProbe extends ClassLoader {
    public static Object incoming;
    public static Object reflect;
    public static Object outgoing;
    public static Object array;
    public static int calls;

    // The loader defines this class separately. Its local allocation sites
    // do not include the concrete classes held by incoming and reflect.
    public static class Reader {
        public static void visit() throws Exception {
            System.out.println(++calls);
            System.out.println(incoming == null ? "empty" : incoming.getClass().getName());
            System.out.println(array.getClass().getName());
            Field field = DefinedStaticReferenceProbe.class.getField("reflect");
            Object value = field.get(null);
            System.out.println(value.getClass().getName());
            System.out.println(value == incoming);
            outgoing = new LinkedList<String>();
            field.set(null, outgoing);
        }
    }

    private Class<?> reader() throws Exception {
        try (InputStream source = getResourceAsStream("Reader.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int n;
            while ((n = source.read(block)) != -1) bytes.write(block, 0, n);
            byte[] data = bytes.toByteArray();
            return defineClass("DefinedStaticReferenceProbe$Reader", data, 0, data.length);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> reader = new DefinedStaticReferenceProbe().reader();
        incoming = new ArrayDeque<String>();
        reflect = new StringBuilder();
        array = new int[3];
        for (int i = 0; i < 2; i++) {
            reader.getMethod("visit").invoke(null);
            System.out.println(outgoing.getClass().getName());
            System.out.println(reflect == outgoing);
            incoming = null;
            reflect = new ArrayDeque<String>();
            array = new String[0];
        }
        System.out.println(calls);
    }
}

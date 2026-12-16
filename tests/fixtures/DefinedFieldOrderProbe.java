import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Field;

public class DefinedFieldOrderProbe extends ClassLoader {
    public static class Instance {
        static { System.out.println("initialize instance"); }
        public int value = 41;
    }
    public static class Failure {
        public static int shared = fail();
        public int value;
        static int fail() { throw new IllegalStateException("field-init"); }
    }

    private Class<?> define(String name) throws Exception {
        try (InputStream source = getResourceAsStream(name + ".bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int n;
            while ((n = source.read(block)) != -1) bytes.write(block, 0, n);
            byte[] data = bytes.toByteArray();
            return defineClass("DefinedFieldOrderProbe$" + name, data, 0, data.length);
        }
    }

    public static void main(String[] args) throws Exception {
        DefinedFieldOrderProbe loader = new DefinedFieldOrderProbe();
        Class<?> type = loader.define("Instance");
        Field field = type.getField("value");
        Class<?> failure = loader.define("Failure");
        Field broken = failure.getField("value");
        Field shared = failure.getField("shared");
        Object instance = null;
        for (int i = 0; i < 12; i++) {
            System.out.println(i);
            try {
                switch (i) {
                    case 0: field.get(null); break;
                    case 1: field.setAccessible(true); field.setInt(null, 5); break;
                    case 2: field.getInt("wrong"); break;
                    case 3: instance = type.getConstructor().newInstance(); break;
                    case 4: System.out.println(field.getInt(instance)); break;
                    case 5: field.setInt(instance, 42); break;
                    case 6: System.out.println(field.get(instance)); break;
                    case 7: broken.getInt(null); break;
                    case 8: broken.getInt("wrong"); break;
                    case 9: broken.setAccessible(true); broken.set(null, 1); break;
                    case 10: shared.getBoolean(null); break;
                    case 11: shared.setInt(null, 1); break;
                }
            } catch (Throwable e) {
                System.out.println(e.getClass().getName());
                if (e instanceof ExceptionInInitializerError) System.out.println(e.getCause());
            }
        }
    }
}

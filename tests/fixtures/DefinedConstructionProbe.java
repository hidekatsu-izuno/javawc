import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;

public class DefinedConstructionProbe extends ClassLoader {
    public abstract static class AbstractType {
        static { System.out.println("initialized abstract"); }
        public AbstractType(int value) { throw new AssertionError(); }
    }

    public enum Choice {
        ONLY;
        static { System.out.println("initialized enum"); }
    }

    private Class<?> define(String name) throws Exception {
        try (InputStream source = getResourceAsStream(name + ".bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int n;
            while ((n = source.read(block)) != -1) bytes.write(block, 0, n);
            byte[] data = bytes.toByteArray();
            return defineClass("DefinedConstructionProbe$" + name, data, 0, data.length);
        }
    }

    static void check(Class<?> abstractType, Class<?> choice) throws Exception {
        Constructor<?> a = abstractType.getConstructor(int.class);
        Constructor<?> e = choice.getDeclaredConstructor(String.class, int.class);
        e.setAccessible(true);
        for (int i = 0; i < 6; i++) {
            try {
                switch (i) {
                    case 0: a.newInstance(); break;
                    case 1: a.newInstance("wrong"); break;
                    case 2: a.newInstance(1); break;
                    case 3: e.newInstance(); break;
                    case 4: e.newInstance(1, "wrong"); break;
                    case 5: e.newInstance("OTHER", 1); break;
                }
                throw new AssertionError("constructed");
            } catch (ReflectiveOperationException | IllegalArgumentException ex) {
                System.out.println(ex);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        check(AbstractType.class, Choice.class);
        DefinedConstructionProbe loader = new DefinedConstructionProbe();
        check(loader.define("AbstractType"), loader.define("Choice"));
    }
}

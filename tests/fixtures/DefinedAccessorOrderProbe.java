import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

public class DefinedAccessorOrderProbe extends ClassLoader {
    public static class Action {
        static { System.out.println("initialize method"); }
        public static void run(int value) { System.out.println(value); }
    }
    public static class Create {
        static { System.out.println("initialize constructor"); }
        public Create(int value) { System.out.println(value); }
    }
    public static class Receiver {
        static { System.out.println("initialize receiver"); }
        public void run() { throw new AssertionError(); }
    }

    private Class<?> define(String name) throws Exception {
        try (InputStream source = getResourceAsStream(name + ".bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int n;
            while ((n = source.read(block)) != -1) bytes.write(block, 0, n);
            byte[] data = bytes.toByteArray();
            return defineClass("DefinedAccessorOrderProbe$" + name, data, 0, data.length);
        }
    }

    public static void main(String[] args) throws Exception {
        DefinedAccessorOrderProbe loader = new DefinedAccessorOrderProbe();
        Method action = loader.define("Action").getMethod("run", int.class);
        Constructor<?> create = loader.define("Create").getConstructor(int.class);
        Method instance = loader.define("Receiver").getMethod("run");
        System.out.println("resolved");
        for (int i = 0; i < 9; i++) {
            System.out.println(i);
            try {
                switch (i) {
                    case 0: action.invoke(null); break;
                    case 1: action.invoke(null, "wrong"); break;
                    case 2: action.invoke(null, 12); break;
                    case 3: create.newInstance("wrong"); break;
                    case 4: create.newInstance(); break;
                    case 5: create.newInstance(34); break;
                    case 6: instance.invoke(null); break;
                    case 7: instance.setAccessible(true); instance.invoke(null); break;
                    case 8: instance.invoke("wrong"); break;
                }
            } catch (Exception e) {
                System.out.println(e.getClass().getName());
            }
        }
    }
}

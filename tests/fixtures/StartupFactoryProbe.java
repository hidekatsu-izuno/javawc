import java.io.*;
import java.io.ObjectInputFilter.Config;
import java.security.Security;
import java.util.function.BinaryOperator;

public class StartupFactoryProbe {
    private static final String KEY = "jdk.serialFilterFactory";
    static int constructions;

    public static class Factory implements BinaryOperator<ObjectInputFilter> {
        public Factory() {
            constructions++;
            System.out.println("construct " + Config.getSerialFilter());
            try { Config.getSerialFilterFactory(); }
            catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        }

        public ObjectInputFilter apply(ObjectInputFilter current, ObjectInputFilter requested) {
            System.out.println("select " + current + " " + requested);
            return current != null ? current : requested;
        }
    }

    public static class Failed extends Factory {
        public Failed() { throw new IllegalArgumentException("bad factory"); }
    }

    public static class Inaccessible extends Factory {
        private Inaccessible() {}
    }

    public static void main(String[] args) throws Exception {
        System.setProperty(KEY, "NotTheStartupValue");
        if (args.length == 0) Security.setProperty(KEY, "StartupFactoryProbe$Factory");
        try {
            verify();
        } catch (ExceptionInInitializerError e) {
            System.out.println(e.getCause());
            try { Config.getSerialFilterFactory(); }
            catch (NoClassDefFoundError failed) { System.out.println(failed.getMessage()); }
        }
    }

    static void verify() throws Exception {
        System.out.println(Config.getSerialFilter());
        System.out.println(constructions);
        try {
            var factory = Config.getSerialFilterFactory();
            System.out.println(factory.getClass().getName());
            System.out.println(factory == Config.getSerialFilterFactory());
        } catch (IllegalStateException e) { System.out.println(e); }
        try { Config.setSerialFilterFactory((a,b) -> b); }
        catch (IllegalStateException e) { System.out.println(e); }
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        try (var out = new ObjectOutputStream(data)) { out.writeObject(new int[]{1, 2}); }
        try (var in = new ObjectInputStream(new ByteArrayInputStream(data.toByteArray()))) {
            in.setObjectInputFilter(Config.createFilter("*"));
            System.out.println(in.getObjectInputFilter());
            in.readObject();
            throw new AssertionError();
        } catch (IllegalStateException | InvalidClassException e) { System.out.println(e); }
        System.out.println(constructions);
    }
}

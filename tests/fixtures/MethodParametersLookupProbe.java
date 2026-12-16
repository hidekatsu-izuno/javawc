import java.lang.reflect.Method;

public class MethodParametersLookupProbe {
    public interface Source<T> {
        T read();
        default String source(String[] labels) { return labels[0]; }
    }

    public static class Base {
        public String join(int number, String[][] names) { return number + names[0][0]; }
        public String join(String[][] names, int number) { throw new AssertionError("wrong order"); }
    }

    public static class Child extends Base implements Source<String> {
        public String read() { return "child"; }
        public String read(long ignored) { throw new AssertionError("wrong arity"); }
        private long hidden(long value) { return value * 2; }
        private long hidden(double ignored) { throw new AssertionError("wrong type"); }
        public String select(boolean flag) { return "flag=" + flag; }
        public String select(int number) { return "number=" + number; }
    }

    private static void change(Class<?>[] parameters) {
        parameters[0] = int.class;
    }

    private static void lookup(Class<?> type, Object instance) throws Exception {
        Method read = type.getDeclaredMethod("read");
        System.out.println(read.getReturnType().getName());
        System.out.println(read.isBridge());
        System.out.println(read.invoke(instance));
        System.out.println(type.getMethod("source", String[].class)
            .invoke(instance, (Object) new String[]{"default"}));
        System.out.println(type.getMethod("join", int.class, String[][].class)
            .invoke(instance, 7, new String[][]{{"th"}}));
        Method hidden = type.getDeclaredMethod("hidden", long.class);
        hidden.setAccessible(true);
        System.out.println(hidden.invoke(instance, 21L));
        try {
            type.getMethod("hidden", long.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("private");
        }
        try {
            type.getDeclaredMethod("join", int.class, String[][].class);
        } catch (NoSuchMethodException expected) {
            System.out.println("inherited");
        }
        System.out.println(type.getMethod("select", boolean.class).invoke(instance, true));
        Class<?>[] parameters = {boolean.class};
        change(parameters);
        System.out.println(type.getMethod("select", parameters).invoke(instance, 8));
    }

    public static void main(String[] args) throws Exception {
        lookup(Child.class, new Child());
    }
}

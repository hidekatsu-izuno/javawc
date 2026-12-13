import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class ComputedHandleProbe {
    static int resolutions, calls;

    public static Object resolve(MethodHandles.Lookup lookup, String name, Class<?> type)
            throws ReflectiveOperationException {
        resolutions++;
        if (name.equals("missing")) return null;
        if (name.equals("bad")) return "not a handle";
        if (name.equals("sum")) {
            return lookup.findStatic(ComputedHandleProbe.class, name, MethodType.methodType(int.class, int[].class));
        }
        return lookup.findVirtual(String.class, "concat", MethodType.methodType(String.class, String.class))
                .bindTo("linked-");
    }

    public static int sum(int... args) {
        calls++;
        if (args.length == 1 && args[0] < 0) throw new IllegalStateException("negative");
        int sum = 0;
        for (int n : args) sum += n;
        return sum;
    }

    public static void main(String[] args) {
        for (int i = 0; i < 2; i++) {
            System.out.println(ComputedHandles.text());
            System.out.println(ComputedHandles.wide());
            System.out.println(ComputedHandles.empty());
            try { ComputedHandles.incompatible(); }
            catch (BootstrapMethodError e) { System.out.println("type " + (e.getCause() instanceof WrongMethodTypeException)); }
            try { ComputedHandles.negative(); }
            catch (BootstrapMethodError e) { System.out.println("target " + (e.getCause() instanceof IllegalStateException)); }
            try { ComputedHandles.bad(); }
            catch (BootstrapMethodError e) { System.out.println("bad " + (e.getCause() instanceof ClassCastException)); }
            try { ComputedHandles.missing(); }
            catch (BootstrapMethodError e) { System.out.println("missing " + (e.getCause() instanceof NullPointerException)); }
            System.out.println(resolutions + "/" + calls);
        }
    }
}

class ComputedHandles {
    static String text() { throw new AssertionError(); }
    static long wide() { throw new AssertionError(); }
    static int empty() { throw new AssertionError(); }
    static String incompatible() { throw new AssertionError(); }
    static int negative() { throw new AssertionError(); }
    static String bad() { throw new AssertionError(); }
    static String missing() { throw new AssertionError(); }
}

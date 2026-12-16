import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

public class ReflectOrderProbe {
    public ReflectOrderProbe(int a, String b) { throw new AssertionError(); }
    public ReflectOrderProbe(String a, int b) { throw new AssertionError(); }
    public ReflectOrderProbe(int a, long b, double c, boolean d) { throw new AssertionError(); }
    public static void test(int a, String b) { throw new AssertionError(); }
    public static void test(String a, int b) { throw new AssertionError(); }
    public static void test(int a, long b, double c, boolean d) { throw new AssertionError(); }

    static void check(Class<?>[] params, Object... arguments) throws Exception {
        Constructor<?> ctor = ReflectOrderProbe.class.getConstructor(params);
        Method method = ReflectOrderProbe.class.getMethod("test", params);
        try { ctor.newInstance(arguments); }
        catch (IllegalArgumentException e) { System.out.println("ctor " + e.getCause()); }
        try { method.invoke(null, arguments); }
        catch (IllegalArgumentException e) { System.out.println("method " + e); }
    }
    public static void main(String[] args) throws Exception {
        check(new Class<?>[]{int.class, String.class}, null, 1);
        check(new Class<?>[]{String.class, int.class}, 1, null);
        Class<?>[] four = {int.class, long.class, double.class, boolean.class};
        check(four, null, null, null, null);
        check(four, 1L, null, 3, true);
        check(four, 1, null, "text", false);
    }
}

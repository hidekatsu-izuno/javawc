import java.lang.reflect.*;
public class ArrayHelperReflectionProbe {
    public static int read(int[] a, int i) { return a[i] * 37; }
    public static void put(Object[] a, int i, Object v) { a[i] = v; }
    public static void main(String[] args) throws Exception {
        int[] array = {1, 2, 3};
        int sum = 0;
        for (int i = 0; i < array.length; i++) sum += read(array, i);
        System.out.println(sum);
        String[] a = new String[1];
        put(a, 0, "ok");
        Method r = ArrayHelperReflectionProbe.class.getMethod("read", int[].class, int.class);
        Method p = ArrayHelperReflectionProbe.class.getMethod("put", Object[].class, int.class, Object.class);
        try { r.invoke(null, array, 3); }
        catch (InvocationTargetException e) { System.out.println(e.getCause().getClass().getName()); }
        try { p.invoke(null, a, 0, new Object()); }
        catch (InvocationTargetException e) { System.out.println(e.getCause().getClass().getName()); }
        System.out.println(a[0]);
    }
}

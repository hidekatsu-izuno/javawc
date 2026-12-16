import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

public class ReflectValidationProbe {
    public ReflectValidationProbe() {}
    public ReflectValidationProbe(int i, String s) {
        if (i == 2) throw new ClassCastException(s);
        throw new NullPointerException(s);
    }
    public void check(int i, String s) {
        if (i == 2) throw new NullPointerException(s);
        throw new ClassCastException(s);
    }
    public static void primitives(boolean flag, byte b, char c, short s, int i, long l, float f, double d) {
        System.out.println(flag + "/" + b + "/" + c + "/" + s + "/" + i + "/" + l + "/" + f + "/" + d);
    }
    public static void main(String[] args) throws Exception {
        ReflectValidationProbe target = new ReflectValidationProbe();
        Method m = ReflectValidationProbe.class.getMethod("check", int.class, String.class);
        Constructor<?> c = ReflectValidationProbe.class.getConstructor(int.class, String.class);
        for (Object receiver : new Object[]{null, "other", new int[1]}) {
            try { m.invoke(receiver); } catch (Exception e) { report(e); }
        }
        for (Object[] a : new Object[][]{null, {1}, {1, "a", 3}, {1, "target"}, {2, "target"},
                {null, "null"}, {3L, "long"}, {"text", "string"}, {true, "boolean"},
                {1, new int[0]}, {1, 99}}) {
            try { m.invoke(target, a); } catch (Exception e) { report(e); }
            try { c.newInstance(a); } catch (Exception e) { report(e); }
        }
        Method all = ReflectValidationProbe.class.getMethod("primitives", boolean.class, byte.class,
                char.class, short.class, int.class, long.class, float.class, double.class);
        Object[] values = {true, (byte) 1, 'a', (byte) 2, 'b', 3, 4L, 5.5f};
        all.invoke(null, values);
        for (int i = 0; i < values.length; i++) {
            Object saved = values[i];
            values[i] = null;
            try { all.invoke(null, values); } catch (Exception e) { report(e); }
            values[i] = saved;
        }
        m.setAccessible(true);
        try { m.invoke(null); } catch (Exception e) { report(e); }
    }
    static void report(Throwable error) {
        while (error != null) {
            System.out.println(error);
            for (StackTraceElement frame : error.getStackTrace()) System.out.println(frame);
            error = error.getCause();
        }
    }
}

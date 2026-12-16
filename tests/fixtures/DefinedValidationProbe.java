import java.lang.invoke.MethodHandles;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public class DefinedValidationProbe {
    public static class Body {
        public Body(int i, String s) {
            if (i == -1) throw new IllegalStateException(s);
            if (i == -2) throw new NullPointerException(s);
        }
        public void fail(RuntimeException cause) {
            if (cause != null) throw cause;
            throw new ClassCastException("inside");
        }
        public int add(int i, String s) { return i + 1; }
    }

    public static void main(String[] args) throws Exception {
        Class<?> type = MethodHandles.lookup().defineClass(
                DefinedValidationProbe.class.getResourceAsStream("/body.bin").readAllBytes());
        Constructor<?> c = type.getConstructor(int.class, String.class);
        Method m = type.getMethod("add", int.class, String.class);
        Object target = c.newInstance(1, null);
        for (Object o : new Object[]{"other", new int[0], null}) {
            try { m.invoke(o, 1, "test"); } catch (Exception e) { report(e); }
        }
        for (Object[] values : new Object[][]{null, {1}, {1, "s", 3}, {null, "s"},
                {1L, "s"}, {"text", "s"}, {1, new int[0]}, {1, 99}, {(byte) 2, null}}) {
            try { System.out.println(m.invoke(target, values)); } catch (Exception e) { report(e); }
            try { System.out.println(c.newInstance(values).getClass().getName()); }
            catch (Exception e) { report(e); }
        }
        Method fail = type.getMethod("fail", RuntimeException.class);
        for (RuntimeException cause : new RuntimeException[]{new IllegalArgumentException("original"), null}) {
            try { fail.invoke(target, cause); }
            catch (InvocationTargetException e) {
                System.out.println(e.getCause() == cause);
                report(e);
            }
        }
        for (int i : new int[]{-1, -2}) {
            try { c.newInstance(i, "constructor"); }
            catch (InvocationTargetException e) { report(e); }
        }
        m.setAccessible(true);
        try { m.invoke(null, 1, "test"); } catch (Exception e) { report(e); }
    }
    static void report(Throwable error) {
        while (error != null) {
            System.out.println(error);
            for (StackTraceElement frame : error.getStackTrace()) System.out.println(frame);
            error = error.getCause();
        }
    }
}

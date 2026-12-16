import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;

@SuppressWarnings("deprecation")
public class ReflectConstructorTraceProbe {
    public static class Target {
        public Target() throws Exception {
            throw new Exception("checked");
        }

        public Target(int value) {
            throw new IllegalStateException("value " + value);
        }
    }

    public static class Outer {
        public Outer() throws Exception {
            Target.class.getConstructor().newInstance();
        }
    }

    public static void factory() throws Exception {
        Target.class.newInstance();
    }

    static void report(Throwable error) {
        while (error != null) {
            System.out.println(error);
            for (StackTraceElement frame : error.getStackTrace()) System.out.println(frame);
            error = error.getCause();
        }
    }

    public static void main(String[] args) throws Exception {
        Constructor<Target> ctor = Target.class.getConstructor(int.class);
        try { ctor.newInstance(42); }
        catch (InvocationTargetException e) { report(e); }
        try { Target.class.newInstance(); }
        catch (Exception e) { report(e); }
        try { Outer.class.getConstructor().newInstance(); }
        catch (InvocationTargetException e) { report(e); }
        try { ReflectConstructorTraceProbe.class.getMethod("factory").invoke(null); }
        catch (InvocationTargetException e) { report(e); }
    }
}

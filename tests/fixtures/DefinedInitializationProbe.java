import java.lang.invoke.MethodHandles;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

public class DefinedInitializationProbe {
    public static class Action {
        static int n = fail();
        static int fail() { throw new IllegalStateException("method-init"); }
        public void instance() { throw new AssertionError("unreachable"); }
        public static void run(int value) { throw new AssertionError("unreachable"); }
    }
    public static class Create {
        static int n = fail();
        static int fail() { throw new IllegalArgumentException("ctor-init"); }
        public Create(int value) { throw new AssertionError("unreachable"); }
    }
    public static class ByName {
        static int n = fail();
        static int fail() { throw new AssertionError("lookup-init"); }
    }
    static Class<?> define(String name) throws Exception {
        return MethodHandles.lookup().defineClass(
                DefinedInitializationProbe.class.getResourceAsStream("/" + name + ".bin").readAllBytes());
    }
    static void report(Throwable failure) {
        while (failure != null) {
            System.out.println(failure);
            for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame);
            failure = failure.getCause();
        }
    }
    public static void main(String[] args) throws Exception {
        Method action = define("Action").getMethod("run", int.class);
        Method instance = action.getDeclaringClass().getMethod("instance");
        Constructor<?> create = define("Create").getConstructor(int.class);
        String name = define("ByName").getName();
        try { instance.invoke(null); } catch (Throwable e) { report(e); }
        try { action.invoke(null); } catch (Throwable e) { report(e); }
        try { create.newInstance("wrong"); } catch (Throwable e) { report(e); }
        instance.setAccessible(true);
        try { instance.invoke(null); } catch (Throwable e) { report(e); }
        try { instance.invoke("wrong"); } catch (Throwable e) { report(e); }
        for (int i = 0; i < 2; i++) {
            try { action.invoke(null, 1); } catch (LinkageError e) { report(e); }
            try { create.newInstance(2); } catch (LinkageError e) { report(e); }
            try { Class.forName(name); } catch (Error e) { report(e); }
        }
    }
}

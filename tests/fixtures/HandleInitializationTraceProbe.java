import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class HandleInitializationTraceProbe {
    static int fail() { throw new IllegalStateException("failed"); }
    public static class Read { public static int n = fail(); }
    public static class Write { public static int n = fail(); }
    public static class Action {
        static int n = fail();
        public static void call() {}
    }
    public static class Construct { static int n = fail(); }

    public static class ConstantRead { public static int n = fail(); }
    public static class ConstantWrite { public static int n = fail(); }
    public static class ConstantAction {
        static int n = fail();
        public static void call() {}
    }
    public static class ConstantConstruct { static int n = fail(); }

    public static class Nested { static int n = fail(); }
    public static void nested() { System.out.println(Nested.n); }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType empty = MethodType.methodType(void.class);
        MethodHandle[] handles = {
            lookup.findStaticGetter(Read.class, "n", int.class),
            lookup.findStaticSetter(Write.class, "n", int.class),
            lookup.findStatic(Action.class, "call", empty),
            lookup.findConstructor(Construct.class, empty),
            HandleConstants.read(), HandleConstants.write(), HandleConstants.call(), HandleConstants.create()
        };
        System.out.println("lookup complete");
        for (int i = 0; i < handles.length; i++) {
            MethodHandle handle = handles[i];
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    switch (i) {
                        case 0: case 4: System.out.println((int) handle.invokeExact()); break;
                        case 1: case 5: handle.invokeExact(42); break;
                        case 2: case 6: handle.invokeExact(); break;
                        case 3: System.out.println((Construct) handle.invokeExact()); break;
                        case 7: System.out.println((ConstantConstruct) handle.invokeExact()); break;
                    }
                    throw new AssertionError("expected failure");
                } catch (LinkageError failure) {
                    System.out.println(i + " " + failure);
                    for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame);
                }
            }
        }

        // The target has already started when its getstatic triggers initialization.
        MethodHandle nested = lookup.findStatic(HandleInitializationTraceProbe.class, "nested", empty);
        try {
            nested.invokeExact();
            throw new AssertionError("expected nested failure");
        } catch (ExceptionInInitializerError failure) {
            for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame);
        }
    }
}

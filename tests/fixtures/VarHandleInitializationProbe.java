import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

public class VarHandleInitializationProbe {
    static int mark(String name) { System.out.println(name); return 42; }
    static int fail() { throw new IllegalStateException("failed"); }
    public static class Parent { public static int value = mark("parent"); }
    public static class Child extends Parent { static int id = mark("child"); }
    public static class Declaring { public static int value = mark("declaring"); }
    public static class Instance {
        static int id = mark("unexpected instance initialization");
        public int value;
    }
    public static class BrokenChild extends Parent { static int id = fail(); }
    public static class Broken {
        public static int value = fail();
        public static String text;
    }
    public static class Reflected { public static int value = fail(); }

    static void access(int mode) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        VarHandle handle;
        switch (mode) {
            case 0: handle = lookup.findStaticVarHandle(Child.class, "value", int.class); break;
            case 1: handle = lookup.unreflectVarHandle(Declaring.class.getField("value")); break;
            case 2: handle = lookup.findStaticVarHandle(BrokenChild.class, "value", int.class); break;
            case 3: handle = lookup.unreflectVarHandle(Reflected.class.getField("value")); break;
            case 4: handle = lookup.findStaticVarHandle(Broken.class, "text", String.class); break;
            default: handle = lookup.findStaticVarHandle(Broken.class, "value", int.class);
        }
        System.out.println("lookup " + mode);
        switch (mode) {
            case 4: System.out.println((String) handle.get()); break;
            case 5: System.out.println((int) handle.getVolatile()); break;
            case 6: handle.set(42); break;
            case 7: System.out.println(handle.compareAndSet(1, 2)); break;
            case 8: System.out.println((int) handle.getAndAdd(1)); break;
            case 9: System.out.println((long) handle.get()); break;
            default: System.out.println((int) handle.get());
        }
    }

    public static void main(String[] args) throws Exception {
        MethodHandles.lookup().unreflectVarHandle(Instance.class.getField("value"));
        for (int mode = 0; mode < 10; mode++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    access(mode);
                } catch (LinkageError failure) {
                    System.out.println(failure);
                    for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame);
                }
            }
        }
    }
}

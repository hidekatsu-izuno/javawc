import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

public class DynamicVarHandleProbe {
    public static class Base {
        public int count = 3;
        private int hidden;
        public static String label = "old";
        static { System.out.println("initialize"); }
    }

    public static class Child extends Base {
        static { System.out.println("initialize child"); }
    }

    static class Direct {
        static int number = 42;
        static { System.out.println("direct initialize"); }
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        VarHandle direct = MethodHandles.lookup().findStaticVarHandle(Direct.class, "number", int.class);
        System.out.println("direct resolved");
        System.out.println((int) direct.get());
        VarHandle count = Variables.count();
        System.out.println("same " + (count == Variables.count()));
        System.out.println(count.coordinateTypes().get(0).getName());
        VarHandle label = Variables.label();
        System.out.println("resolved");
        System.out.println("static " + label.get());
        label.set("new");
        System.out.println(Base.label);
        Child value = new Child();
        System.out.println((int) count.get(value));
        count.set(value, 9);
        System.out.println(value.count);
        value.count = 12;
        System.out.println((int) count.get(value));
        for (int i = 0; i < 5; i++) {
            for (int n = 0; n < 2; n++) {
                try {
                    switch (i) {
                        case 0: Variables.missing(); break;
                        case 1: Variables.hidden(); break;
                        case 2: Variables.mismatch(); break;
                        case 3: Variables.wrongType(); break;
                        default: Variables.wrongResult();
                    }
                    throw new AssertionError();
                } catch (LinkageError e) {
                    Throwable cause = e.getCause();
                    if (e instanceof NoSuchFieldError) System.out.println(e.getMessage());
                    System.out.println(i + " " + e.getClass().getName() + " "
                            + (cause == null ? "-" : cause.getClass().getName()));
                }
            }
        }
    }
}

// Replaced by WriteVariables after javac checks the callers.
class Variables {
    static native VarHandle count();
    static native VarHandle label();
    static native VarHandle missing();
    static native VarHandle hidden();
    static native VarHandle mismatch();
    static native VarHandle wrongType();
    static native Object wrongResult();
}

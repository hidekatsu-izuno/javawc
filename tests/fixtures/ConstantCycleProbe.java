import java.lang.invoke.MethodHandles;

public class ConstantCycleProbe {
    private static int calls;
    public static Object resolve(MethodHandles.Lookup caller, String name, Class<?> type, Object... args) {
        System.out.println("resolve " + name);
        calls++;
        if (name.equals("broken")) throw new IllegalStateException();
        if (name.equals("diamond") && (args[0] != args[1] || !args[2].equals("ok")))
            throw new AssertionError();
        return name;
    }

    public static void main(String[] args) {
        System.out.println("started");
        for (int pass = 0; pass < 2; pass++) {
            for (int n = 0; n < 4; n++) {
                try {
                    switch (n) {
                        case 0: Cycles.self(); break;
                        case 1: Cycles.left(); break;
                        case 2: Cycles.right(); break;
                        default: Cycles.failure();
                    }
                    throw new AssertionError();
                } catch (StackOverflowError | BootstrapMethodError expected) {
                    System.out.println(expected.getClass().getName());
                }
            }
            System.out.println(Cycles.ok());
            System.out.println(Cycles.diamond());
            System.out.println(calls);
        }
    }
}

class Cycles {
    static native Object self();
    static native Object left();
    static native Object right();
    static native Object failure();
    static native Object ok();
    static native Object diamond();
}

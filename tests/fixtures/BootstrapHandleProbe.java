import java.lang.invoke.CallSite;
import java.lang.invoke.ConstantCallSite;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

interface Action { int run(); }
class HandleTarget {
    static { System.out.println("initialized"); }
    public int value;
    public static int shared;
    public int read() { return value; }
    public static int bad(Object ignored) { return 0; }
}

public class BootstrapHandleProbe {
    public static int argument(MethodHandles.Lookup lookup, String name, Class<?> type) {
        System.out.println("argument " + name);
        return 1;
    }
    public static int constant(MethodHandles.Lookup lookup, String name, Class<?> type, int value) {
        System.out.println("constant " + name);
        return 41 + value;
    }
    public static CallSite site(MethodHandles.Lookup lookup, String name, MethodType type) {
        System.out.println("site " + name);
        return new ConstantCallSite(MethodHandles.constant(int.class, 42));
    }
    static int invoke(int index) {
        switch (index) {
            case 0: return BootstrapHandles.GETTER();
            case 1: return BootstrapHandles.STATIC_GETTER();
            case 2: return BootstrapHandles.SETTER();
            case 3: return BootstrapHandles.STATIC_SETTER();
            case 4: return BootstrapHandles.VIRTUAL();
            case 5: return BootstrapHandles.SPECIAL();
            case 6: return BootstrapHandles.INTERFACE_VIRTUAL();
            case 7: return BootstrapHandles.STATIC();
            default: return BootstrapHandles.control();
        }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 9; i++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    System.out.println(invoke(i));
                } catch (Throwable error) {
                    System.out.println(i + " " + error + " / " + error.getCause());
                }
            }
        }
    }
}

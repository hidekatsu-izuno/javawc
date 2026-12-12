import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.MethodType.methodType;
public class HandleCleanupOnlyProbe {
    static final Error e = new Error();
    public static double fail() { throw e; }
    public static double cleanup(Throwable t, double result) {
        System.out.println(t == e);
        System.out.println(result == 0);
        return 2.0;
    }
    public static void main(String[] args) throws Throwable {
        var target = lookup().findStatic(HandleCleanupOnlyProbe.class, "fail", methodType(double.class));
        var handler = lookup().findStatic(HandleCleanupOnlyProbe.class, "cleanup", methodType(double.class, Throwable.class, double.class));
        try {
            System.out.println((double) tryFinally(target, handler).invokeExact());
        } catch (Error caught) { System.out.println(caught == e); }
    }
}

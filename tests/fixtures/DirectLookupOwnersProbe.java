import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

class LookupBase {
    static { System.out.println("base init"); }
    public static int inherited(int x) { return x + 1; }
}
class LookupChild extends LookupBase {
    static { System.out.println("child init"); }
    static int local(int x) { return x * x; }
}
interface LookupContract {
    static int twice(int x) { return x * 2; }
}
public class DirectLookupOwnersProbe {
    public static int same(int x) { return x - 1; }
    private static int argument() { System.out.println("argument"); return 6; }
    public static void main(String[] args) throws Throwable {
        MethodHandle inherited = MethodHandles.lookup().findStatic(LookupChild.class,
                "inherited", MethodType.methodType(int.class, int.class));
        System.out.println("resolved");
        System.out.println((int) inherited.invokeExact(argument()));
        System.out.println((int) MethodHandles.lookup().findStatic(LookupChild.class,
                "local", MethodType.methodType(int.class, int.class)).invokeExact(argument()));
        System.out.println((int) MethodHandles.lookup().findStatic(LookupContract.class,
                "twice", MethodType.methodType(int.class, int.class)).invokeExact(argument()));
        System.out.println((int) MethodHandles.lookup().findStatic(DirectLookupOwnersProbe.class,
                "same", MethodType.methodType(int.class, int.class)).invokeExact(argument()));
    }
}

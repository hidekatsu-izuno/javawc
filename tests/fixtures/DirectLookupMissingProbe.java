import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

final class DirectLookupAbsent {}

public class DirectLookupMissingProbe {
    private static void accept(int i, DirectLookupAbsent value) { System.out.println("called"); }
    private static int argument() {
        System.out.println("evaluated");
        return 7;
    }
    private static void run() throws Throwable {
        DirectLookupAbsent absent = null;
        MethodHandles.lookup().findStatic(DirectLookupMissingProbe.class, "accept",
                MethodType.methodType(void.class, int.class, DirectLookupAbsent.class))
                .invokeExact(argument(), absent);
    }
    private static void unresolvedCall(MethodHandle h, boolean exact) throws Throwable {
        DirectLookupAbsent absent = null;
        if (exact) h.invokeExact(argument(), absent);
        else h.invoke(argument(), absent);
    }
    public static void main(String[] args) throws Throwable {
        System.out.println("before");
        try { run(); }
        catch (NoClassDefFoundError expected) { System.out.println(expected.getClass().getName()); }
        System.out.println("after lookup");
        for (int i = 0; i < 4; i++) {
            MethodHandle h = i < 2 ? MethodHandles.identity(Object.class) : null;
            try { unresolvedCall(h, (i & 1) == 0); }
            catch (Throwable e) { System.out.println(e.getClass().getName()); }
        }
    }
}

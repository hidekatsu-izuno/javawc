import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

class LookupFixedBase {
    protected final int inherited(int value) { return value + 3; }
}
public final class DirectLookupVirtualProbe extends LookupFixedBase {
    int state = 5;
    public int accumulate(int delta) { return state += delta; }

    private int run() throws Throwable {
        MethodHandle h = MethodHandles.lookup().findVirtual(DirectLookupVirtualProbe.class,
                "accumulate", MethodType.methodType(int.class, int.class));
        int a = (int) h.invokeExact(this, 6);
        int b = (int) h.invokeExact(this, a + 1);
        int c = (int) MethodHandles.lookup().findVirtual(DirectLookupVirtualProbe.class,
                "read", MethodType.methodType(int.class)).invokeExact(this);
        return a + b + c;
    }
    public final int read() { return inherited(state); }
    public static void main(String[] args) throws Throwable {
        System.out.println(new DirectLookupVirtualProbe().run());
    }
}

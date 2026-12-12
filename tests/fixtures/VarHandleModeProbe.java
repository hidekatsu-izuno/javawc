import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.invoke.VarHandle.AccessMode;
import java.nio.ByteOrder;

public class VarHandleModeProbe {
    final int fixed = 3;
    static String name;
    volatile long count;

    static void check(VarHandle h) {
        System.out.println(h.varType().getName() + " " + h.coordinateTypes());
        for (AccessMode mode : AccessMode.values()) {
            System.out.println(mode.ordinal() + " " + h.isAccessModeSupported(mode)
                    + " " + h.accessModeType(mode).toMethodDescriptorString());
        }
    }

    public static void main(String[] args) throws Exception {
        for (AccessMode mode : AccessMode.values()) {
            if (AccessMode.valueFromMethodName(mode.methodName()) != mode
                    || AccessMode.valueOf(mode.name()) != mode) {
                throw new AssertionError(mode);
            }
            System.out.println(mode.name() + " " + mode.methodName());
        }
        try {
            AccessMode.valueFromMethodName("bad");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        var lookup = MethodHandles.lookup();
        var type = VarHandleModeProbe.class;
        check(lookup.findVarHandle(type, "fixed", int.class));
        check(lookup.findStaticVarHandle(type, "name", String.class));
        check(lookup.findVarHandle(type, "count", long.class));
        check(MethodHandles.arrayElementVarHandle(boolean[].class));
        check(MethodHandles.arrayElementVarHandle(double[].class));
        check(MethodHandles.arrayElementVarHandle(String[][].class));
        check(MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.LITTLE_ENDIAN));
        check(MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.BIG_ENDIAN));
        check(MethodHandles.byteArrayViewVarHandle(float[].class, ByteOrder.LITTLE_ENDIAN));
        VarHandle ints = MethodHandles.arrayElementVarHandle(int[].class);
        System.out.println(ints.isAccessModeSupported(AccessMode.GET_AND_ADD));
        try {
            ints.accessModeType(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null type");
        }
        try {
            ints.isAccessModeSupported(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null support");
        }
    }
}

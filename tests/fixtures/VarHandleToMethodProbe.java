import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.invoke.WrongMethodTypeException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import static java.lang.invoke.VarHandle.AccessMode.*;

public class VarHandleToMethodProbe {
    public String text = "before";
    public static final int fixed = 3;
    public static class Static {
        public static long value = initialize();
        static long initialize() {
            System.out.println("initialized");
            return 17L;
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        VarHandle number = lookup.findStaticVarHandle(Static.class, "value", long.class);
        MethodHandle load = number.toMethodHandle(GET);
        System.out.println("created " + load.type());
        System.out.println((long) load.invokeExact());
        number.toMethodHandle(SET_RELEASE).invokeExact(23L);
        System.out.println((long) number.toMethodHandle(GET_AND_ADD).invokeExact(4L));
        System.out.println(Static.value);
        try {
            System.out.println((int) load.invokeExact());
        } catch (WrongMethodTypeException expected) {
            System.out.println("wrong type");
        }
        VarHandle field = lookup.findVarHandle(VarHandleToMethodProbe.class, "text", String.class);
        VarHandleToMethodProbe instance = new VarHandleToMethodProbe();
        System.out.println((boolean) field.toMethodHandle(COMPARE_AND_SET).invokeExact(instance, "before", "after"));
        System.out.println((String) field.toMethodHandle(GET).bindTo(instance).invokeExact());
        System.out.println((String) field.toMethodHandle(GET_AND_SET).invokeExact(instance, (String) null));
        System.out.println(instance.text);

        VarHandle array = MethodHandles.arrayElementVarHandle(int[].class);
        for (VarHandle.AccessMode mode : VarHandle.AccessMode.values()) {
            MethodHandle handle = array.toMethodHandle(mode);
            if (handle.type() != array.accessModeType(mode)) throw new AssertionError(mode);
            int[] values = {0, 5};
            Object[] arguments = {values, 1, mode.methodName().startsWith("weak") ? 6 : 5, 3};
            Object result = handle.invokeWithArguments(java.util.Arrays.copyOf(arguments, handle.type().parameterCount()));
            System.out.println(mode + " " + result + " " + values[1]);
        }

        VarHandle view = MethodHandles.byteBufferViewVarHandle(int[].class, ByteOrder.BIG_ENDIAN);
        ByteBuffer buffer = ByteBuffer.allocateDirect(8);
        view.toMethodHandle(SET).invokeExact(buffer, 0, 12);
        System.out.println((int) view.toMethodHandle(GET_AND_ADD).invokeExact(buffer, 0, 7));
        System.out.println(buffer.getInt(0));
        VarHandle bytes = MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);
        byte[] data = new byte[8];
        bytes.toMethodHandle(SET).invokeExact(data, 1, 99);
        System.out.println((int) bytes.toMethodHandle(GET).invokeExact(data, 1));
        MethodHandle denied = lookup.findStaticVarHandle(VarHandleToMethodProbe.class, "fixed", int.class)
                .toMethodHandle(SET);
        System.out.println(denied.type());
        try {
            denied.invokeExact(5);
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected);
        }
        try {
            array.toMethodHandle(null);
        } catch (NullPointerException expected) {
            System.out.println("null mode");
        }
    }
}

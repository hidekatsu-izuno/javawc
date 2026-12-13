import java.lang.invoke.*;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.VarHandle.AccessMode.*;

public class VarHandleInvokerProbe {
    public static int first = 10;
    public static int second = 22;

    public static void main(String[] args) throws Throwable {
        VarHandle ints = arrayElementVarHandle(int[].class);
        int[] a = {4, 7};
        MethodType getType = ints.accessModeType(GET);
        MethodHandle exact = varHandleExactInvoker(GET, getType);
        MethodHandle get = varHandleInvoker(GET, getType);
        System.out.println(exact.type());
        System.out.println(exact == varHandleExactInvoker(GET, getType));
        System.out.println(get == varHandleInvoker(GET, getType));
        System.out.println(get != exact && get != varHandleInvoker(GET_VOLATILE, getType));
        System.out.println((int) exact.invokeExact(ints, a, 1));
        MethodHandle set = varHandleExactInvoker(SET_RELEASE, ints.accessModeType(SET_RELEASE));
        set.invokeExact(ints, a, 1, 9);
        System.out.println((int) get.bindTo(ints).invokeExact(a, 1));
        MethodHandle cas = varHandleInvoker(COMPARE_AND_SET, ints.accessModeType(COMPARE_AND_SET));
        System.out.println((boolean) cas.invokeExact(ints, a, 0, 4, 20));
        System.out.println((int) exact.invokeExact(ints, a, 0));
        System.out.println((int) exactInvoker(exact.type()).invokeExact(exact, ints, a, 1));
        for (VarHandle.AccessMode mode : VarHandle.AccessMode.values()) {
            MethodType type = ints.accessModeType(mode);
            for (MethodHandle op : new MethodHandle[]{varHandleInvoker(mode, type), varHandleExactInvoker(mode, type)}) {
                // A mismatched expected value keeps weak CAS deterministic.
                int[] values = {5};
                Object[] inputs = {ints, values, 0, mode.methodName().startsWith("weak") ? 6 : 5, 3};
                Object result = op.invokeWithArguments(java.util.Arrays.copyOf(inputs, type.parameterCount() + 1));
                System.out.println(mode + " " + result + " " + values[0]);
            }
        }
        MethodType widened = MethodType.methodType(long.class, Object.class, int.class);
        MethodHandle read = varHandleInvoker(GET, widened);
        System.out.println((long) read.invokeExact(ints, (Object) a, 1));
        VarHandle longs = arrayElementVarHandle(long[].class);
        System.out.println((long) read.invokeExact(longs, (Object) new long[]{66}, 0));
        try {
            System.out.println((long) varHandleExactInvoker(GET, widened).invokeExact(ints, (Object) a, 1));
        } catch (WrongMethodTypeException expected) { System.out.println("exact"); }
        VarHandle x = lookup().findStaticVarHandle(VarHandleInvokerProbe.class, "first", int.class);
        VarHandle y = lookup().findStaticVarHandle(VarHandleInvokerProbe.class, "second", int.class);
        MethodHandle inc = varHandleInvoker(GET_AND_ADD, x.accessModeType(GET_AND_ADD));
        System.out.println((int) inc.invokeExact(x, 1));
        System.out.println((int) inc.invokeExact(y, 2));
        System.out.println(first + " " + second);
        VarHandle objects = arrayElementVarHandle(Object[].class);
        try {
            varHandleExactInvoker(GET_AND_ADD, MethodType.methodType(void.class)).invokeExact(objects);
        } catch (RuntimeException expected) { System.out.println(expected.getClass().getName()); }
        try {
            System.out.println((int) exact.invokeExact((VarHandle) null, a, 0));
        } catch (NullPointerException expected) { System.out.println("null target"); }
        try { varHandleInvoker(null, getType); }
        catch (NullPointerException expected) { System.out.println("null mode"); }
        try { varHandleExactInvoker(GET, null); }
        catch (NullPointerException expected) { System.out.println("null type"); }
        for (int slots : new int[]{253, 254, 255}) {
            try {
                System.out.println(varHandleInvoker(GET, MethodType.genericMethodType(slots)).type().parameterCount());
            } catch (IllegalArgumentException expected) { System.out.println("too many"); }
        }
    }
}

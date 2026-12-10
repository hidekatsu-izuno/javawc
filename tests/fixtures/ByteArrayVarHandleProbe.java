import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.ByteOrder;
import java.util.Arrays;

public final class ByteArrayVarHandleProbe {
    private static void error(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            String detail = ex instanceof IndexOutOfBoundsException || ex.getClass() == IllegalArgumentException.class
                    ? " " + ex.getMessage()
                    : "";
            System.out.println(label + " " + ex.getClass().getSimpleName() + detail);
        }
    }

    public static void main(String[] args) throws Exception {
        VarHandle shortLE = MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.LITTLE_ENDIAN);
        VarHandle charBE = MethodHandles.byteArrayViewVarHandle(char[].class, ByteOrder.BIG_ENDIAN);
        VarHandle intLE = MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);
        VarHandle intBE = MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.BIG_ENDIAN);
        VarHandle longBE = MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.BIG_ENDIAN);
        VarHandle longLE = MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.LITTLE_ENDIAN);
        VarHandle floatBE = MethodHandles.byteArrayViewVarHandle(float[].class, ByteOrder.BIG_ENDIAN);
        VarHandle doubleLE = MethodHandles.byteArrayViewVarHandle(double[].class, ByteOrder.LITTLE_ENDIAN);
        byte[] bytes = new byte[12];

        shortLE.set(bytes, 1, (short) 0xcafe);
        System.out.println("short/char " + (short) shortLE.get(bytes, 1) + " " + (int) (char) charBE.get(bytes, 1));
        charBE.set(bytes, 2, (char) 0xff11);
        System.out.println("char " + (int) (char) charBE.get(bytes, 2) + " " + (short) shortLE.get(bytes, 2));

        intBE.set(bytes, 3, 0x89abcdef);
        System.out.println("int " + Integer.toHexString((int) intBE.get(bytes, 3)) + " "
                + Integer.toHexString((int) intLE.get(bytes, 3)) + " " + (long) intBE.get(bytes, 3));
        longBE.set(bytes, 4, 0x89abcdef01234567L);
        System.out.println("long " + Long.toHexString((long) longBE.get(bytes, 4))
                + " " + Long.toHexString((long) longLE.get(bytes, 4)));
        floatBE.set(bytes, 1, Float.intBitsToFloat(0x7fc01234));
        System.out.println("float " + Integer.toHexString(Float.floatToRawIntBits((float) floatBE.get(bytes, 1))));
        doubleLE.set(bytes, 1, Double.longBitsToDouble(0x8000000000000000L));
        System.out.println("double " + Long.toHexString(Double.doubleToRawLongBits((double) doubleLE.get(bytes, 1))));
        System.out.println("bytes " + Arrays.toString(bytes));

        Object base = bytes;
        Integer index = 7;
        Object narrow = (byte) -7;
        longLE.set(base, (short) 2, narrow);
        intLE.set(bytes, index, (short) -23);
        Object boxed = intLE.get(base, index);
        Number number = (Number) intLE.get(bytes, (Object) index);
        System.out.println("adapt " + boxed.getClass().getSimpleName() + " " + boxed + " " + number
                + " " + (double) intLE.get(bytes, 7));
        intLE.get(bytes, 7);
        error("arity", () -> intLE.get(bytes));
        error("receiver", () -> intLE.get((Object) "bytes", 0));
        error("long index", () -> intLE.get(bytes, 0L));
        error("wide setter", () -> intLE.set(bytes, 0, 1L));
        error("wrong wrapper", () -> intLE.set(bytes, 0, (Object) 1L));
        error("null wrapper", () -> intLE.set(bytes, 0, (Integer) null));
        error("narrow result", () -> System.out.println((int) longLE.get(bytes, 0)));
        error("wrong reference result", () -> System.out.println((String) intLE.get(bytes, 0)));
        error("negative", () -> intLE.get(bytes, -1));
        error("outside", () -> intLE.get(bytes, Integer.MAX_VALUE));
        error("short storage", () -> intLE.get(new byte[3], 0));
        long before = (long) longBE.get(bytes, 4);
        error("no partial store", () -> longBE.set(bytes, 5, 0L));
        System.out.println("unchanged " + (before == (long) longBE.get(bytes, 4)));
        error("null storage", () -> intLE.get((byte[]) null, 0));
        error("null VarHandle", () -> ((VarHandle) null).get(bytes, 0));

        error("unsupported byte", () -> MethodHandles.byteArrayViewVarHandle(byte[].class, ByteOrder.BIG_ENDIAN));
        error("unsupported object", () -> MethodHandles.byteArrayViewVarHandle(String[][].class, ByteOrder.BIG_ENDIAN));
        error("not array", () -> MethodHandles.byteArrayViewVarHandle(int.class, ByteOrder.BIG_ENDIAN));
        error("null type", () -> MethodHandles.byteArrayViewVarHandle(null, ByteOrder.BIG_ENDIAN));
        error("null order", () -> MethodHandles.byteArrayViewVarHandle(int[].class, null));

        System.out.println("types " + intLE.varType().getName() + " "
                + intLE.coordinateTypes().get(0).getName() + " "
                + intLE.coordinateTypes().get(1).getName());
        try {
            VarHandle.class.getDeclaredMethod("toString");
            System.out.println("description " + intLE);
        } catch (NoSuchMethodException ex) {
            System.out.println("description inherited");
        }
        Method get = VarHandle.class.getMethod("get", Object[].class);
        Method set = VarHandle.class.getMethod("set", Object[].class);
        System.out.println("erased " + get.getReturnType().getName() + " " + set.getReturnType().getName()
                + " " + get.isVarArgs() + " " + Modifier.isNative(get.getModifiers()));
        try {
            get.invoke(intLE, (Object) new Object[]{bytes, 0});
        } catch (InvocationTargetException ex) {
            System.out.println("reflective invoke " + ex.getCause().getClass().getSimpleName());
        }
    }
}

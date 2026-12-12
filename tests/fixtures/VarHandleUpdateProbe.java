import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;

public class VarHandleUpdateProbe {
    static volatile long counter = Long.MAX_VALUE;
    static Object shared;
    private byte number = 127;
    private double decimal = 1.25;
    private final int fixed = 1;

    static void fails(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
    }

    static void number(Object array, Object increment) {
        VarHandle handle = MethodHandles.arrayElementVarHandle(array.getClass());
        Object old = handle.getAndAdd(array, 0, increment);
        System.out.println(handle.varType().getName() + " " + old + " " + handle.get(array, 0));
    }

    static void views() {
        for (ByteOrder order : new ByteOrder[]{ByteOrder.LITTLE_ENDIAN, ByteOrder.BIG_ENDIAN}) {
            byte[] bytes = new byte[12];
            VarHandle ints = MethodHandles.byteArrayViewVarHandle(int[].class, order);
            VarHandle floats = MethodHandles.byteArrayViewVarHandle(float[].class, order);
            try {
                System.out.println((int) ints.getAndSet(bytes, 4, 0x12345678));
                System.out.println((int) ints.getAndAddAcquire(bytes, 4, 1));
                System.out.println((int) ints.getAndBitwiseXorRelease(bytes, 4, 0xff));
                System.out.println(bytes[4] + " " + bytes[7]);
                System.out.println((float) floats.getAndSet(bytes, 0, -1.5f));
                System.out.println((float) floats.get(bytes, 0));
                fails(() -> ints.getAndAdd(bytes, 1, 1));
            } catch (UnsupportedOperationException e) {
                System.out.println("unsupported");
            }
            fails(() -> floats.getAndAdd(bytes, 0, 1f));
        }
    }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        var type = VarHandleUpdateProbe.class;
        var receiver = new VarHandleUpdateProbe();
        VarHandle count = lookup.findStaticVarHandle(type, "counter", long.class);
        VarHandle sharedHandle = lookup.findStaticVarHandle(type, "shared", Object.class);
        VarHandle number = lookup.findVarHandle(type, "number", byte.class);
        VarHandle decimal = lookup.findVarHandle(type, "decimal", double.class);
        VarHandle fixed = lookup.findVarHandle(type, "fixed", int.class);
        System.out.println((long) count.getAndAdd(1));
        System.out.println(counter);
        System.out.println((long) count.getAndBitwiseOr(3L));
        System.out.println((long) count.getAndBitwiseAndAcquire(7L));
        System.out.println((long) count.getAndBitwiseXorRelease(4L));
        System.out.println(counter);
        System.out.println((int) number.getAndAddRelease(receiver, (byte) 1));
        System.out.println(receiver.number);
        System.out.println((double) decimal.getAndAddAcquire(receiver, 1.5f));
        System.out.println(receiver.decimal);
        System.out.println(sharedHandle.getAndSetRelease(receiver) == null);
        System.out.println(sharedHandle.getAndSetAcquire(null) == receiver && shared == null);
        fails(() -> fixed.getAndSet(receiver, 3));
        fails(() -> sharedHandle.getAndAdd(1));
        fails(() -> decimal.getAndBitwiseOr(receiver, 1.0));
        fails(() -> number.getAndAdd(receiver, 1));
        fails(() -> count.getAndAdd());
        number(new byte[]{127}, (byte) 1);
        number(new short[]{32767}, (short) 1);
        number(new char[]{'A'}, (char) 1);
        number(new int[]{Integer.MAX_VALUE}, 1);
        number(new long[]{Long.MIN_VALUE}, -1L);
        number(new float[]{-1.25f}, 3.5f);
        number(new double[]{0.5}, 1.75);
        boolean[] flag = {false};
        VarHandle bool = MethodHandles.arrayElementVarHandle(boolean[].class);
        System.out.println(bool.getAndBitwiseOrAcquire(flag, 0, true));
        System.out.println(bool.getAndBitwiseXor(flag, 0, true));
        System.out.println(bool.getAndBitwiseAndRelease(flag, 0, false));
        fails(() -> bool.getAndAdd(flag, 0, true));
        int[] ints = {42};
        VarHandle bits = MethodHandles.arrayElementVarHandle(int[].class);
        System.out.println((int) bits.getAndBitwiseAnd(ints, 0, 15));
        System.out.println((int) bits.getAndBitwiseOrRelease(ints, 0, 16));
        System.out.println((int) bits.getAndBitwiseXorAcquire(ints, 0, 7));
        System.out.println(ints[0]);
        String[] strings = {"old"};
        VarHandle objects = MethodHandles.arrayElementVarHandle(Object[].class);
        System.out.println((String) objects.getAndSet(strings, 0, "new") + " " + strings[0]);
        fails(() -> objects.getAndSet(strings, 0, new Object()));
        fails(() -> objects.getAndSet(strings, 1, "x"));
        views();

        counter = 0;
        Thread[] threads = new Thread[2];
        long[] totals = new long[2];
        for (int i = 0; i < threads.length; i++) {
            int index = i;
            threads[i] = new Thread(() -> {
                for (int j = 0; j < 25; j++) {
                    totals[index] += (long) count.getAndAdd(1L);
                    Thread.yield();
                }
            });
            threads[i].start();
        }
        for (Thread t : threads) t.join();
        System.out.println("threads " + counter + " " + (totals[0] + totals[1]));
    }
}

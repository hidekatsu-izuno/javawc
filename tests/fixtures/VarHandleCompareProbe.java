import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;

public class VarHandleCompareProbe {
    private volatile int count;
    private static long total = 10;
    private Object value;
    private final int fixed = 1;
    private static double decimal = -0.0;

    static void fails(Runnable action) {
        try {
            action.run();
            throw new AssertionError("missing exception");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    static void change(Object array, Object initial, Object replacement) {
        VarHandle h = MethodHandles.arrayElementVarHandle(array.getClass());
        boolean ok = h.compareAndSet(array, (short) 0, initial, replacement);
        Object old = h.compareAndExchangeAcquire(array, 0, initial, replacement);
        System.out.println(h.varType().getName() + " " + ok + " " + old);
    }

    static void views() {
        for (ByteOrder order : new ByteOrder[]{ByteOrder.LITTLE_ENDIAN, ByteOrder.BIG_ENDIAN}) {
            byte[] data = new byte[16];
            VarHandle h = MethodHandles.byteArrayViewVarHandle(int[].class, order);
            try {
                boolean ok = h.compareAndSet(data, 4, 0, 0x12345678);
                int old = (int) h.compareAndExchange(data, 4, 0x12345678, -1);
                System.out.println(ok + " " + old + " " + data[4]);
                fails(() -> h.compareAndSet(data, 1, 0, 1));
            } catch (UnsupportedOperationException e) {
                System.out.println("unsupported");
            }
            try {
                h.setVolatile(data, 0, -123);
                System.out.println((int) h.getAcquire(data, 0));
                fails(() -> h.getOpaque(data, 1));
            } catch (UnsupportedOperationException e) {
                System.out.println(e.getMessage());
            }
            VarHandle shorts = MethodHandles.byteArrayViewVarHandle(short[].class, order);
            fails(() -> shorts.compareAndSet(data, 0, (short) 0, (short) 1));
        }
    }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        var type = VarHandleCompareProbe.class;
        var receiver = new VarHandleCompareProbe();
        VarHandle count = lookup.findVarHandle(type, "count", int.class);
        VarHandle totalHandle = lookup.findStaticVarHandle(type, "total", long.class);
        VarHandle fixed = lookup.findVarHandle(type, "fixed", int.class);
        VarHandle value = lookup.findVarHandle(type, "value", Object.class);
        VarHandle decimalHandle = lookup.findStaticVarHandle(type, "decimal", double.class);
        System.out.println(count.compareAndSet(receiver, 0, 17));
        System.out.println(count.compareAndSet(receiver, 0, 2));
        System.out.println((long) count.compareAndExchange((Object) receiver, (byte) 17, 5));
        System.out.println(receiver.count);
        System.out.println((long) totalHandle.compareAndExchangeRelease(10L, 22L));
        System.out.println(totalHandle.compareAndSet(10, 12) + " " + total);
        System.out.println(decimalHandle.compareAndSet(0.0, 5.0));
        System.out.println(decimalHandle.compareAndSet(-0.0, 3.0) + " " + decimal);
        String a = new String("equal");
        String b = new String("equal");
        System.out.println(value.compareAndSet(receiver, null, a));
        System.out.println(value.compareAndSet(receiver, b, null));
        System.out.println(value.compareAndExchange(receiver, a, b) == a && receiver.value == b);
        fails(() -> fixed.compareAndSet(receiver, 1, 2));
        fails(() -> count.compareAndSet(receiver, 5L, 2));
        fails(() -> count.compareAndSet((VarHandleCompareProbe) null, 0, 1));
        fails(() -> count.compareAndSet(0, 1));
        change(new boolean[1], false, true);
        change(new byte[1], (byte) 0, (byte) -100);
        change(new short[1], (short) 0, (short) -1000);
        change(new char[1], (char) 0, '猫');
        change(new int[1], 0, -18);
        change(new long[1], 0L, 9876543210L);
        change(new float[1], 0.0f, -1.5f);
        change(new double[1], 0.0, 2.75);
        change(new String[1], null, "new");
        VarHandle floats = MethodHandles.arrayElementVarHandle(float[].class);
        float nan = Float.intBitsToFloat(0x7fc00001);
        float[] fs = {nan};
        System.out.println(floats.compareAndSet(fs, 0, Float.NaN, 1f));
        System.out.println(floats.compareAndSet(fs, 0, nan, 2f));
        VarHandle objects = MethodHandles.arrayElementVarHandle(Object[].class);
        String[] words = {a};
        System.out.println(objects.compareAndSet(words, 0, b, "different"));
        fails(() -> objects.compareAndSet(words, 0, b, new Object()));
        fails(() -> objects.compareAndSet(words, -1, null, null));
        System.out.println(objects.compareAndExchange(words, 0, a, b) == a && words[0] == b);
        count.setOpaque(receiver, 5);
        System.out.println((int) count.getVolatile(receiver));
        objects.setRelease(words, 0, a);
        System.out.println(objects.getAcquire(words, 0) == a);
        totalHandle.setVolatile(33L);
        System.out.println((long) totalHandle.getOpaque());
        views();
        Thread[] threads = new Thread[2];
        for (int i = 0; i < threads.length; i++) {
            threads[i] = new Thread(() -> {
                for (int n = 0; n < 20; n++) {
                    int old;
                    do {
                        old = (int) count.getVolatile(receiver);
                        Thread.yield();
                    } while (!count.weakCompareAndSet(receiver, old, old + 1));
                }
            });
            threads[i].start();
        }
        for (Thread thread : threads) thread.join();
        System.out.println("threads " + receiver.count);
    }
}

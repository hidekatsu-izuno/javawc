import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

public class VarHandleDeniedProbe {
    public static class Target {
        static { System.out.println("initialized"); }
        public static final int fixed = 17;
    }

    public static void main(String[] args) throws Exception {
        VarHandle fixed = MethodHandles.lookup().findStaticVarHandle(Target.class, "fixed", int.class);
        VarHandle flags = MethodHandles.arrayElementVarHandle(boolean[].class);
        VarHandle view = MethodHandles.byteBufferViewVarHandle(short[].class, ByteOrder.nativeOrder());
        VarHandle bytes = MethodHandles.byteArrayViewVarHandle(short[].class, ByteOrder.nativeOrder());
        System.out.println("lookup complete");
        for (int i = 0; i < 8; i++) {
            try {
                switch (i) {
                    case 0: fixed.set(1); break;
                    case 1: fixed.set((byte) 1); break;
                    case 2: System.out.println(fixed.compareAndSet(1, 2)); break;
                    case 3: fixed.getAndAdd(2); break;
                    case 4: System.out.println((boolean) flags.getAndAdd(new boolean[2], 0, true)); break;
                    case 5: System.out.println((short) view.getAndAdd(ByteBuffer.allocate(4), 0, (short) 1)); break;
                    case 6: System.out.println((short) bytes.getVolatile(new byte[4], 0)); break;
                    case 7: System.out.println((short) bytes.getAndSet(new byte[4], 0, (short) 1)); break;
                }
            } catch (UnsupportedOperationException failure) {
                System.out.println(i + " " + failure);
            }
        }
        System.out.println((int) fixed.get());
    }
}

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.channels.FileChannel;
import java.nio.file.Paths;
import static java.nio.file.StandardOpenOption.*;

public class ByteBufferVarHandleProbe {
    static final VarHandle INTS = MethodHandles.byteBufferViewVarHandle(int[].class, ByteOrder.LITTLE_ENDIAN);

    static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + " " + e.getMessage());
        }
    }

    static void check(ByteBuffer buffer) {
        buffer.position(3).limit(21);
        INTS.set(buffer, 1, 0x12345678);
        System.out.println("shared " + buffer.getInt(1) + " " + buffer.position() + " " + buffer.limit());
        ByteBuffer slice = buffer.slice();
        INTS.set(slice, 1, (short) 12);
        System.out.println("slice " + INTS.get(buffer.duplicate(), 4));
        attempt(() -> INTS.set(slice.asReadOnlyBuffer(), 1, 2));
        attempt(() -> INTS.get(buffer, -1));
        attempt(() -> INTS.set(buffer, 18, 9));
        attempt(() -> INTS.getOpaque(slice, 0));
        attempt(() -> INTS.setVolatile(buffer.asReadOnlyBuffer(), 0, 1));
        attempt(() -> {
            INTS.setRelease(slice, 1, 10);
            System.out.println("aligned " + INTS.getAcquire(buffer, 4));
            System.out.println("compare " + INTS.compareAndSet(slice, 1, 10, 11));
            System.out.println("add " + (int) INTS.getAndAdd(buffer, 4, 2));
            System.out.println("xor " + (int) INTS.getAndBitwiseXor(buffer, 4, 15));
        });
        System.out.println("after " + INTS.get(slice.asReadOnlyBuffer(), 1));
    }

    static void typed(Class<?> array, Object value, ByteOrder order) {
        VarHandle handle = MethodHandles.byteBufferViewVarHandle(array, order);
        ByteBuffer b = ByteBuffer.allocateDirect(16);
        handle.set((Object) b, (byte) 1, value);
        System.out.println(handle.varType().getName() + " " + handle.get(b, 1) + " " + b.get(1));
        System.out.println(handle.coordinateTypes() + " " +
                handle.accessModeType(VarHandle.AccessMode.GET_AND_SET).toMethodDescriptorString());
        for (var mode : VarHandle.AccessMode.values())
            System.out.print(handle.isAccessModeSupported(mode) ? "1" : "0");
        System.out.println();
    }

    public static void main(String[] args) throws Exception {
        for (ByteOrder order : new ByteOrder[]{ByteOrder.LITTLE_ENDIAN, ByteOrder.BIG_ENDIAN}) {
            typed(short[].class, (short) -300, order);
            typed(char[].class, 'A', order);
            typed(int[].class, -2147483647, order);
            typed(long[].class, 0x123456789abcdefL, order);
            typed(float[].class, 2.75f, order);
            typed(double[].class, -1.5, order);
        }
        check(ByteBuffer.allocate(24));
        check(ByteBuffer.allocateDirect(24));
        try (FileChannel file = FileChannel.open(Paths.get(args[0]), CREATE_NEW, READ, WRITE)) {
            var mapped = file.map(FileChannel.MapMode.READ_WRITE, 0, 24);
            check(mapped);
            var shifted = file.map(FileChannel.MapMode.READ_WRITE, 1, 20);
            attempt(() -> INTS.getVolatile(shifted, 0));
            System.out.println("shifted " + (int) INTS.getAndAdd(shifted, 3, 5));
            System.out.println("original " + (int) INTS.get(mapped, 4));
            shifted.force();
            mapped.force();
            System.out.println("mapped " + INTS.get(file.map(FileChannel.MapMode.READ_ONLY, 0, 24), 4));
        }
        attempt(() -> INTS.get((ByteBuffer) null, 0));
        attempt(() -> MethodHandles.byteBufferViewVarHandle(int.class, ByteOrder.LITTLE_ENDIAN));
        attempt(() -> MethodHandles.byteBufferViewVarHandle(boolean[].class, ByteOrder.BIG_ENDIAN));
    }
}

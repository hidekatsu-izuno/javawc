import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.LongBuffer;
import java.nio.ReadOnlyBufferException;
import java.util.Arrays;

public final class LongBufferProbe {
    private static void byteView(boolean direct, ByteOrder order) {
        ByteBuffer bytes = direct ? ByteBuffer.allocateDirect(31) : ByteBuffer.allocate(31);
        bytes.order(order);
        bytes.position(1);
        bytes.limit(27);
        LongBuffer words = bytes.asLongBuffer();
        words.put(new long[] {0x1020304050607080L, Long.MIN_VALUE, 0x102030405060708L});
        System.out.println(words + ":" + words.order() + ":" + words.isDirect() + ":" + words.hasArray());
        System.out.println(Long.toHexString(bytes.getLong(1)) + ":" + bytes.getLong(9) + ":" + bytes.position());
        words.flip();
        words.get();
        LongBuffer slice = words.slice();
        LongBuffer readOnly = slice.asReadOnlyBuffer();
        slice.put(1, -4294967297L);
        long[] values = new long[2];
        readOnly.get(values);
        System.out.println(Arrays.toString(values) + ":" + words.get(2));
        try {
            readOnly.put(0, 3L);
        } catch (ReadOnlyBufferException expected) {
            System.out.println(readOnly.isReadOnly() + ":" + readOnly.hasArray());
        }
        words.compact();
        words.flip();
        System.out.println(words.get() + ":" + words.get() + ":" + words.position());
    }

    public static void main(String[] args) {
        long[] source = {31, 0x0123456789abcdefL, -0x900000000L, 14, 99};
        LongBuffer wrapped = LongBuffer.wrap(source, 1, 3);
        wrapped.mark();
        System.out.println(wrapped + ":" + wrapped.arrayOffset() + ":" + (source == wrapped.array()) + ":" + wrapped.order());
        LongBuffer slice = wrapped.slice();
        System.out.println(slice.arrayOffset() + ":" + (slice.duplicate().array() == source));
        wrapped.get();
        wrapped.reset();
        slice.put(1, 0x200000003L);
        System.out.println(Long.toHexString(wrapped.get()) + ":" + wrapped.get());
        long[] result = {0, 0, 0};
        wrapped.get(result, 1, 1);
        System.out.println(Arrays.toString(result) + ":" + wrapped.position());
        try {
            wrapped.get();
        } catch (BufferUnderflowException exhausted) {
            System.out.println(exhausted.getClass().getSimpleName());
        }
        LongBuffer a = LongBuffer.allocate(3);
        a.put(source, 1, 3);
        a.flip();
        LongBuffer b = LongBuffer.wrap(source, 1, 3);
        System.out.println(a.equals(b) + ":" + a.compareTo(b) + ":" + a.hashCode() + ":" + b.hashCode());
        b.put(2, Long.MAX_VALUE);
        System.out.println(a.equals(b) + ":" + a.compareTo(b));
        // Transfer an overlapping range in logical order.
        a.position(1);
        LongBuffer left = a.duplicate();
        left.position(0);
        left.limit(2);
        a.put(left.slice());
        a.flip();
        long[] copied = new long[3];
        a.get(copied);
        System.out.println(Arrays.toString(copied));
        byteView(false, ByteOrder.BIG_ENDIAN);
        byteView(false, ByteOrder.LITTLE_ENDIAN);
        byteView(true, ByteOrder.BIG_ENDIAN);
        byteView(true, ByteOrder.LITTLE_ENDIAN);
    }
}

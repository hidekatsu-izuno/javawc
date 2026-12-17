import java.util.BitSet;
import java.util.Arrays;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.LongBuffer;

public class BitSetLongBufferProbe {
    static void read(LongBuffer buffer) {
        buffer.put(0, 9).put(1, 3).put(2, Long.MIN_VALUE).put(3, 0).put(4, 99);
        buffer.position(1);
        buffer.limit(4);
        buffer.mark();
        BitSet copy = BitSet.valueOf(buffer);
        System.out.println(copy + "/" + copy.size());
        System.out.println(buffer.reset().position() + "/" + buffer.limit());
        System.out.println(BitSet.valueOf(buffer.asReadOnlyBuffer()).equals(copy));
        buffer.put(1, 0);
        System.out.println(Arrays.toString(copy.toLongArray()));
        buffer.position(3);
        System.out.println(BitSet.valueOf(buffer).size());
        buffer.position(4);
        System.out.println(BitSet.valueOf(buffer).isEmpty());
    }
    public static void main(String[] args) {
        read(LongBuffer.allocate(5));
        read(ByteBuffer.allocate(40).asLongBuffer());
        read(ByteBuffer.allocateDirect(40).order(ByteOrder.LITTLE_ENDIAN).asLongBuffer());
        System.out.println(BitSet.valueOf(new long[]{1, 0, 2}));
        System.out.println(BitSet.valueOf(ByteBuffer.wrap(new byte[]{1, -128, 0})));
    }
}

import java.nio.ByteBuffer;
import java.nio.ByteOrder;

public class BufferAlignmentProbe {
    static void check(ByteBuffer buffer) {
        buffer.order(ByteOrder.LITTLE_ENDIAN);
        buffer.position(3).mark().limit(29);
        for (int unit : new int[]{-1, 0, 1, 2, 3, 4, 8, 16}) {
            try {
                System.out.println(unit + "/" + buffer.alignmentOffset(5, unit)
                        + "/" + buffer.alignmentOffset(Integer.MAX_VALUE, unit));
                ByteBuffer aligned = buffer.alignedSlice(unit);
                System.out.println(aligned.isDirect() + "/" + aligned.isReadOnly() + "/"
                        + aligned.order() + "/" + aligned.position() + "/" + aligned.limit()
                        + "/" + aligned.capacity());
                System.out.println(aligned.alignmentOffset(0, unit) + "/"
                        + aligned.alignmentOffset(aligned.limit(), unit));
                if (aligned.hasRemaining()) {
                    System.out.println(aligned.get(0));
                    if (!aligned.isReadOnly()) {
                        int index = aligned.get(0);
                        aligned.put(0, (byte) 99);
                        System.out.println(buffer.get(index));
                        aligned.put(0, (byte) index);
                    }
                }
            } catch (RuntimeException ex) {
                System.out.println(ex);
            }
        }
        System.out.println(buffer.reset().position() + "/" + buffer.limit());
        try { buffer.alignmentOffset(-1, 3); }
        catch (IllegalArgumentException ex) { System.out.println(ex); }
        try { buffer.alignedSlice(0); }
        catch (IllegalArgumentException ex) { System.out.println(ex); }
    }

    public static void main(String[] args) {
        for (ByteBuffer b : new ByteBuffer[]{ByteBuffer.allocate(48), ByteBuffer.allocateDirect(48)}) {
            b.position(3);
            ByteBuffer slice = b.slice();
            for (int i = 0; i < slice.capacity(); i++) slice.put(i, (byte)i);
            check(slice);
            check(slice.asReadOnlyBuffer());
            if (b.isDirect()) {
                b.position(1).limit(2);
                ByteBuffer empty = b.alignedSlice(8);
                System.out.println(empty.capacity() + "/" + empty.alignmentOffset(0, 8));
            }
        }
    }
}

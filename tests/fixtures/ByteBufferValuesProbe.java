import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.IntBuffer;
import java.nio.LongBuffer;

public final class ByteBufferValuesProbe {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        ByteBuffer a = ByteBuffer.wrap(new byte[] {0, 10, -128, 5, -1, 7}, 1, 4);
        ByteBuffer b = ByteBuffer.allocateDirect(6);
        b.put(new byte[] {10, -128, 5, -1});
        b.flip();
        b.order(ByteOrder.LITTLE_ENDIAN);
        a.mark();
        b.mark();
        System.out.println(a);
        System.out.println(b);
        System.out.println(a.asReadOnlyBuffer());
        System.out.println(b.asReadOnlyBuffer());
        System.out.println(a.equals(a));
        System.out.println(a.equals(b));
        System.out.println(a.equals(b.asReadOnlyBuffer()));
        System.out.println(a.equals(null));
        System.out.println(a.equals("x"));
        System.out.println(a.hashCode() + ":" + b.hashCode());
        System.out.println(a.compareTo(b));
        b.put(1, (byte) 127);
        System.out.println(a.equals(b));
        System.out.println(a.compareTo(b));
        System.out.println(b.compareTo(a));
        System.out.println(b.hashCode());
        Comparable raw = a;
        System.out.println(raw.compareTo(b));
        try { raw.compareTo("x"); }
        catch (ClassCastException expected) { System.out.println("wrong type"); }
        try { a.compareTo(null); }
        catch (NullPointerException expected) { System.out.println(expected); }
        System.out.println(a.position() + ":" + b.position());
        a.reset();
        b.reset();
        ByteBuffer tail = a.slice();
        tail.limit(1);
        System.out.println(tail.compareTo(a));
        System.out.println(a.compareTo(tail));
        System.out.println(ByteBuffer.allocate(0).hashCode());
        IntBuffer ints = IntBuffer.wrap(new int[] {2, -3, 1});
        System.out.println(ints.equals(ints.duplicate()) + ":" + ints.hashCode());
        LongBuffer longs = LongBuffer.wrap(new long[] {1L << 32, -1L});
        System.out.println(longs.compareTo(longs.slice()) + ":" + longs.hashCode());
    }
}

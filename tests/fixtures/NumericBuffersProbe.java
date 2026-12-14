import java.nio.*;
import java.util.Arrays;

public class NumericBuffersProbe {
    static void shorts() {
        short[] source = {9, Short.MIN_VALUE, -3, 0, Short.MAX_VALUE, 2};
        ShortBuffer a = ShortBuffer.wrap(source, 1, 4);
        ShortBuffer b = a.slice();
        System.out.println(a);
        System.out.println(b.arrayOffset() + ":" + (b.array() == source) + ":" + b.order());
        System.out.println(b.compareTo(ShortBuffer.wrap(new short[] {Short.MAX_VALUE})));
        ShortBuffer c = ShortBuffer.allocate(4);
        c.put(b);
        c.flip();
        System.out.println(a.equals(c) + ":" + a.hashCode() + ":" + c.hashCode());
        ShortBuffer ro = c.asReadOnlyBuffer();
        System.out.println(ro.isReadOnly() + ":" + ro.hasArray() + ":" + ro.get());
        try { ro.put((short) 1); }
        catch (ReadOnlyBufferException e) { System.out.println("read only"); }
        c.position(2);
        c.compact().put((short) 10);
        System.out.println(c.position() + ":" + Arrays.toString(c.array()));
        b.clear();
        b.position(1);
        b.mark();
        System.out.println(b.get());
        b.reset();
        System.out.println(b.get());
        try { b.get(4); }
        catch (IndexOutOfBoundsException e) { System.out.println("bad index"); }
        try { b.get(new short[5]); }
        catch (BufferUnderflowException e) { System.out.println("underflow"); }
    }

    static void floats() {
        FloatBuffer a = FloatBuffer.wrap(new float[] {Float.NaN, -0.0f, 3.5f, -4.5f, Float.POSITIVE_INFINITY});
        FloatBuffer b = FloatBuffer.wrap(new float[] {Float.intBitsToFloat(0x7fc12345), +0.0f, 3.5f, -4.5f, Float.POSITIVE_INFINITY});
        System.out.println(a.equals(b) + ":" + a.compareTo(b) + ":" + a.hashCode() + ":" + b.hashCode());
        b.put(0, Float.POSITIVE_INFINITY);
        System.out.println(a.compareTo(b) + ":" + b.compareTo(a));
        b.put(0, Float.NaN);
        b.limit(3);
        System.out.println(a.compareTo(b) + ":" + a.equals(b));
        FloatBuffer copy = FloatBuffer.allocate(5);
        copy.put(a.duplicate());
        copy.flip();
        System.out.println(copy.equals(a.asReadOnlyBuffer()));
        System.out.println(Float.floatToRawIntBits(copy.get(1)));
    }

    static void doubles() {
        DoubleBuffer a = DoubleBuffer.wrap(new double[] {Double.NaN, -0.0, 1.2, Double.NEGATIVE_INFINITY});
        DoubleBuffer b = DoubleBuffer.wrap(new double[] {Double.longBitsToDouble(0x7ff8000000000001L), 0, 1.2, Double.NEGATIVE_INFINITY});
        System.out.println(a.equals(b) + ":" + a.compareTo(b) + ":" + a.hashCode() + ":" + b.hashCode());
        b.put(0, 1.0);
        System.out.println(a.compareTo(b) + ":" + b.compareTo(a));
        DoubleBuffer copy = DoubleBuffer.allocate(4);
        copy.put(a.duplicate());
        copy.flip();
        System.out.println(copy.equals(a.asReadOnlyBuffer()));
        System.out.println(Double.doubleToRawLongBits(copy.get(1)));
    }

    static void view(ByteBuffer bytes) {
        bytes.position(1);
        ShortBuffer shorts = bytes.asShortBuffer();
        shorts.put(new short[] {1, -7, Short.MIN_VALUE, Short.MAX_VALUE});
        shorts.flip();
        short[] data = new short[4];
        shorts.get(data);
        System.out.println(shorts.isDirect() + ":" + shorts.order() + ":" + shorts.capacity() + ":" + Arrays.toString(data));
        System.out.println(bytes.getShort(3));
        FloatBuffer floats = bytes.asFloatBuffer();
        floats.put(new float[] {3.5f, -0.0f, -2.75f});
        floats.flip();
        System.out.println(Float.floatToRawIntBits(bytes.getFloat(5)));
        floats.position(1);
        FloatBuffer tail = floats.slice();
        tail.put(0, 0.5f);
        System.out.println(floats.get(1) == 0.5f);
        floats.compact();
        System.out.println(floats.position() + ":" + (floats.get(1) == -2.75f));
        DoubleBuffer doubles = bytes.asDoubleBuffer();
        doubles.put(0, -55.125).put(1, 1.25);
        DoubleBuffer read = doubles.asReadOnlyBuffer();
        double[] dst = new double[2];
        read.get(dst);
        System.out.println(read.isReadOnly() + ":" + (dst[0] == -55.125) + ":" + (dst[1] == 1.25));
        System.out.println(bytes.position() + ":" + (bytes.getDouble(1) == -55.125));
    }

    public static void main(String[] args) {
        shorts();
        floats();
        doubles();
        view(ByteBuffer.allocate(28));
        view(ByteBuffer.allocateDirect(28).order(ByteOrder.LITTLE_ENDIAN));
    }
}

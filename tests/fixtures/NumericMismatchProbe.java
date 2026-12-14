import java.nio.*;

public class NumericMismatchProbe {
    public static void main(String[] args) {
        ShortBuffer a = ShortBuffer.wrap(new short[] {7, -5, -8, 1}, 1, 3);
        ShortBuffer b = ByteBuffer.allocateDirect(6).asShortBuffer();
        b.put(a.duplicate()).flip();
        System.out.println(a.mismatch(b));
        b.put(1, (short) 0);
        System.out.println(a.mismatch(b));
        FloatBuffer x = FloatBuffer.wrap(new float[] {Float.NaN, -0.0f, 1.5f});
        FloatBuffer y = FloatBuffer.wrap(new float[] {Float.intBitsToFloat(0x7fc12345), 0.0f, 1.5f});
        System.out.println(x.mismatch(y));
        System.out.println(x.mismatch(y.limit(2)));
        System.out.println(x.mismatch(y.put(0, 0.0f)));
        DoubleBuffer p = DoubleBuffer.wrap(new double[] {Double.NaN, -0.0, 1.5});
        DoubleBuffer q = DoubleBuffer.wrap(new double[] {Double.longBitsToDouble(0x7ff8000000000001L), 0.0, 1.5});
        System.out.println(p.mismatch(q));
        System.out.println(p.mismatch(q.put(2, 3.0)));
        System.out.println(q.mismatch(p.limit(1)));
        try { p.mismatch(null); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}

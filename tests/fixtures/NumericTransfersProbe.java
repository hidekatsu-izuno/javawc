import java.nio.*;
import java.util.Arrays;

public class NumericTransfersProbe {
    public static void main(String[] args) {
        ShortBuffer a = ShortBuffer.wrap(new short[] {1, 2, 3, 4, 5});
        a.put(1, a, 0, 4);
        System.out.println(a.position() + ":" + Arrays.toString(a.array()));
        short[] dest = new short[4];
        a.get(2, dest, 1, 3);
        System.out.println(Arrays.toString(dest));
        FloatBuffer b = ByteBuffer.allocate(24).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer();
        b.put(1, new float[] {1.5f, 2.5f, -3.25f});
        FloatBuffer c = ByteBuffer.allocateDirect(16).asFloatBuffer();
        c.put(0, b, 1, 3);
        System.out.println(c.position() + ":" + c.slice(0, 3).equals(b.slice(1, 3)));
        DoubleBuffer d = ByteBuffer.allocateDirect(32).asDoubleBuffer();
        d.put(1, new double[] {-15.25, 3.125});
        DoubleBuffer e = DoubleBuffer.allocate(4).put(2, d, 1, 2);
        System.out.println(e.position() + ":" + (e.get(2) == -15.25) + ":" + (e.get(3) == 3.125));
        try { d.asReadOnlyBuffer().put(1, d, 0, 2); }
        catch (ReadOnlyBufferException expected) { System.out.println("read only"); }
    }
}

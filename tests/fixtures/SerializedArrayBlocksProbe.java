import java.io.*;
import java.util.Arrays;

public class SerializedArrayBlocksProbe {
    static class Output extends ByteArrayOutputStream {
        int calls;
        @Override public void write(byte[] data, int off, int len) {
            calls++;
            super.write(data, off, len);
        }
    }

    static class Input extends ByteArrayInputStream {
        int calls;
        Input(byte[] data) { super(data); }
        @Override public int read(byte[] data, int off, int len) {
            calls++;
            return super.read(data, off, Math.min(7, len));
        }
    }

    static byte[] write(ByteArrayOutputStream sink, Object[] values) throws IOException {
        ObjectOutputStream out = new ObjectOutputStream(sink);
        for (Object v : values) {
            out.writeObject(v);
            out.writeObject(v);
        }
        out.close();
        return sink.toByteArray();
    }

    static void read(ByteArrayInputStream source, Object[] values) throws Exception {
        ObjectInputStream in = new ObjectInputStream(source);
        Object[] result = new Object[values.length];
        for (int i = 0; i < result.length; i++) {
            result[i] = in.readObject();
            if (result[i] != in.readObject()) throw new AssertionError("handle");
        }
        if (!Arrays.deepEquals(values, result)) throw new AssertionError("contents");
        in.close();
    }

    public static void main(String[] args) throws Exception {
        for (int n : new int[]{0, 127, 128, 255, 256, 257, 512, 1024, 2051}) {
            boolean[] z = new boolean[n];
            char[] c = new char[n];
            short[] s = new short[n];
            int[] a = new int[n];
            long[] b = new long[n];
            float[] f = new float[n];
            double[] d = new double[n];
            for (int i = 0; i < n; i++) {
                z[i] = i % 3 != 0;
                c[i] = (char)(i * 39871);
                s[i] = (short) c[i];
                a[i] = i * 0x9900abcd;
                b[i] = i * 0x8888abcd00001111L;
                f[i] = Float.intBitsToFloat(a[i]);
                d[i] = Double.longBitsToDouble(b[i]);
            }
            if (n != 0) {
                f[0] = -0f;
                d[0] = -0d;
                f[n-1] = Float.intBitsToFloat(0xff812345);
                d[n-1] = Double.longBitsToDouble(0xfff0123456789abcL);
            }
            Object[] values = {a, c, z, b, s, f, d};
            byte[] data = write(new ByteArrayOutputStream(), values);
            System.out.println(n + "/" + data.length + "/" + Arrays.hashCode(data));
            read(new ByteArrayInputStream(data), values);
            if (n == 2051) {
                Output output = new Output();
                if (!Arrays.equals(data, write(output, values))) throw new AssertionError("custom output");
                Input input = new Input(data);
                read(input, values);
                if (output.calls == 0 || input.calls == 0) throw new AssertionError("override");
                try {
                    read(new ByteArrayInputStream(data, 0, data.length - 10), values);
                    throw new AssertionError("truncated");
                } catch (EOFException expected) {
                    System.out.println("EOF");
                }
            }
        }
    }
}

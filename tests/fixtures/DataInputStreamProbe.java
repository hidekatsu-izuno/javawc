import java.io.ByteArrayInputStream;
import java.io.DataInput;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;

public class DataInputStreamProbe {
    private static DataInputStream input(int... values) {
        byte[] bytes = new byte[values.length];
        for (int i = 0; i < values.length; i++) {
            bytes[i] = (byte) values[i];
        }
        return new DataInputStream(new ByteArrayInputStream(bytes));
    }

    public static void main(String[] args) throws Exception {
        DataInputStream stream = input(0, 129, 255, 254, 128, 0, 255, 255, 216, 52,
                0x89, 0xab, 0xcd, 0xef, 0x80, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
                0x80, 0, 0, 0, 0x7f, 0xf8, 0, 0, 0, 0, 0, 7);
        System.out.println("scalar=" + stream.readBoolean() + "/" + stream.readBoolean()
                + "/" + stream.readByte() + "/" + stream.readUnsignedByte()
                + "/" + stream.readShort() + "/" + stream.readUnsignedShort()
                + "/" + (int) stream.readChar() + "/" + stream.readInt()
                + "/" + stream.readLong() + "/" + Float.floatToRawIntBits(stream.readFloat())
                + "/" + Double.doubleToRawLongBits(stream.readDouble()));
        try {
            stream.readByte();
        } catch (IOException e) {
            System.out.println("scalar-eof=" + e.getClass().getName() + "/" + e.getMessage());
        }

        byte[] output = {9, 9, 9, 9, 9, 9};
        stream = input(1, 2, 3, 4);
        stream.readFully(output, 1, 2);
        try {
            stream.readFully(output, 3, 3);
        } catch (IOException e) {
            System.out.println("partial=" + e.getClass().getName() + "/"
                    + output[0] + "/" + output[1] + "/" + output[2] + "/"
                    + output[3] + "/" + output[4] + "/" + output[5]);
        }
        for (int mode = 0; mode < 4; mode++) {
            try {
                if (mode == 0) stream.readFully(null, 0, 0);
                if (mode == 1) stream.readFully(output, 9, 0);
                if (mode == 2) stream.readFully(output, 0, -1);
                if (mode == 3) stream.readFully(output, 5, 2);
                System.out.println("bounds=" + mode + "/ok");
            } catch (RuntimeException e) {
                System.out.println("bounds=" + mode + "/" + e.getClass().getName());
            } catch (IOException e) {
                System.out.println("bounds=" + mode + "/" + e.getClass().getName());
            }
        }
        stream = input(8, 9, 10);
        System.out.println("bulk=" + stream.read(output) + "/" + output[2] + "/"
                + stream.read(output, 1, 2));
        stream = input(8, 9, 10);
        stream.readFully(output, 0, 0);
        System.out.println("empty=" + stream.readUnsignedByte());

        Trace source = new Trace();
        stream = new Wrapped(source);
        System.out.println("callback-short=" + stream.readUnsignedShort() + "/" + source.calls);
        System.out.println("callback-int=" + stream.readInt() + "/" + source.calls);
        try {
            stream.readLong();
        } catch (IOException e) {
            System.out.println("callback-long=" + e.getClass().getName() + "/" + source.calls);
        }
        Trace shortSource = new Trace();
        shortSource.next = 7;
        try {
            new DataInputStream(shortSource).readInt();
        } catch (IOException e) {
            System.out.println("callback-eof=" + e.getClass().getName() + "/" + shortSource.calls);
        }
        Trace skipSource = new Trace();
        stream = new DataInputStream(skipSource);
        System.out.println("skip=" + stream.skipBytes(-1) + "/" + stream.skipBytes(10)
                + "/" + stream.skipBytes(10) + "/" + skipSource.calls);

        utf("utf", input(0, 15, 'x', 0, 0xc0, 0x80, 0xc2, 0xa9, 0xed, 0xa0, 0xb4,
                0xed, 0xb4, 0x9e, 0xed, 0xbf, 0xbf));
        utf("overlong", input(0, 5, 0xc1, 0x81, 0xe0, 0x80, 0x81));
        utf("empty-utf", input(0, 0));
        utf("invalid-lead", input(0, 2, 'x', 0xf0));
        utf("invalid-two", input(0, 3, 'x', 0xc2, 'y'));
        utf("invalid-three", input(0, 3, 0xe0, 0x80, 'y'));
        utf("partial-utf", input(0, 2, 'x', 0xc2));
        utf("short-utf", input(0, 3, 'x', 0xc2));
        utf("callback-utf", new Callback(2));
        utf("callback-empty-utf", new Callback(0));
        utf("null-utf", null);
        utf("null-stream-utf", new DataInputStream(null));

        try (DataInputStream resource = new DataInputStream(
                DataInputStreamProbe.class.getResourceAsStream("DataInputStreamProbe.class"))) {
            System.out.println("class-file=" + Integer.toHexString(resource.readInt())
                    + "/" + resource.readUnsignedShort() + "/" + resource.readUnsignedShort());
        }
        System.out.println("exception="
                + DataInputStream.class.getMethod("readInt").getExceptionTypes()[0].getName());
    }

    private static void utf(String label, DataInput source) {
        try {
            String value = source instanceof DataInputStream
                    ? ((DataInputStream) source).readUTF() : DataInputStream.readUTF(source);
            StringBuilder result = new StringBuilder(label);
            result.append('=').append(value.length());
            for (int i = 0; i < value.length(); i++) {
                result.append('/').append((int) value.charAt(i));
            }
            System.out.println(result.toString());
        } catch (IOException e) {
            System.out.println(label + "=" + e.getClass().getName() + "/" + e.getMessage());
        } catch (NullPointerException e) {
            System.out.println(label + "=" + e.getClass().getName());
        }
    }

    private static final class Wrapped extends DataInputStream {
        Wrapped(InputStream source) { super(source); }
        @Override public int read() { return 99; }
    }

    private static final class Trace extends InputStream {
        final StringBuilder calls = new StringBuilder();
        int next = 1;
        boolean stalled;

        @Override public int read() {
            calls.append('s');
            return next <= 9 ? next++ : -1;
        }

        @Override public int read(byte[] target, int offset, int count) {
            calls.append('b').append(offset).append(':').append(count).append(',');
            if (!stalled) {
                stalled = true;
                return 0;
            }
            if (next > 9) return -1;
            int size = Math.min(count, Math.min(2, 10 - next));
            for (int i = 0; i < size; i++) target[offset + i] = (byte) next++;
            return size;
        }

        @Override public long skip(long count) {
            calls.append('k').append((int) count).append(',');
            int size = Math.min((int) count, Math.min(3, 10 - next));
            next += size;
            return size;
        }
    }

    private static final class Callback implements DataInput {
        private final int length;
        Callback(int length) { this.length = length; }

        @Override public int readUnsignedShort() {
            System.out.println("utf-size=" + length);
            return length;
        }
        @Override public void readFully(byte[] bytes, int offset, int length) {
            System.out.println("utf-read=" + bytes.length + "/" + offset + "/" + length);
            if (length == 2) {
                bytes[offset] = (byte) 0xc2;
                bytes[offset + 1] = (byte) 0xa9;
            }
        }
        @Override public void readFully(byte[] bytes) { throw new AssertionError(); }
        @Override public int skipBytes(int count) { throw new AssertionError(); }
        @Override public boolean readBoolean() { throw new AssertionError(); }
        @Override public byte readByte() { throw new AssertionError(); }
        @Override public int readUnsignedByte() { throw new AssertionError(); }
        @Override public short readShort() { throw new AssertionError(); }
        @Override public char readChar() { throw new AssertionError(); }
        @Override public int readInt() { throw new AssertionError(); }
        @Override public long readLong() { throw new AssertionError(); }
        @Override public float readFloat() { throw new AssertionError(); }
        @Override public double readDouble() { throw new AssertionError(); }
        @Override public String readLine() { throw new AssertionError(); }
        @Override public String readUTF() { throw new AssertionError(); }
    }
}

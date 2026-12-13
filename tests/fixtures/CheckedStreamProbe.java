import java.io.*;
import java.nio.ByteBuffer;
import java.util.zip.*;

public final class CheckedStreamProbe {
    static final byte[] data = new byte[40017];
    static class Failing extends OutputStream {
        public void write(int b) throws IOException { throw new IOException("write failed"); }
    }

    static void streams(Checksum sum) throws IOException {
        System.out.println(sum.getClass().getName() + " " + sum.getValue());
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (CheckedOutputStream out = new CheckedOutputStream(bytes, sum)) {
            out.write(0x1ff);
            out.write(data, 5, data.length - 9);
            out.write(new byte[]{1,2,3});
            System.out.println((sum == out.getChecksum()) + " " + sum.getValue());
        }
        long expected = sum.getValue();
        sum.reset();
        try (CheckedInputStream in = new CheckedInputStream(new ByteArrayInputStream(bytes.toByteArray()), sum)) {
            System.out.println((sum == in.getChecksum()) + " " + in.read() + " " + sum.getValue());
            System.out.println(in.skip(-1) + " " + in.skip(1025) + " " + sum.getValue());
            System.out.println(in.read(new byte[12], 3, 7) + " " + sum.getValue());
            System.out.println(in.skip(Long.MAX_VALUE) + " " + in.read() + " " + sum.getValue());
            if (expected != sum.getValue()) throw new AssertionError();
        }
        try (CheckedInputStream in = new CheckedInputStream(new ByteArrayInputStream(new byte[]{42}), sum)) {
            System.out.println(in.read(new byte[10]) + " " + in.read(new byte[10]) + " " + sum.getValue());
        }
        try (CheckedOutputStream out = new CheckedOutputStream(new Failing(), sum)) {
            out.write(data);
        } catch (IOException ex) {
            System.out.println(ex.getMessage() + " " + sum.getValue());
        }
        sum.reset();
        for (int i = 0; i < data.length; i++) sum.update(data[i]);
        System.out.println(sum.getValue());
        sum.reset();
        sum.update(data, 0, data.length);
        System.out.println(sum.getValue());
        try { sum.update(data, -1, 0); }
        catch (ArrayIndexOutOfBoundsException ex) { System.out.println("bounds"); }
        try { sum.update(null, 0, 1); }
        catch (NullPointerException ex) { System.out.println("null"); }
    }

    public static void main(String[] args) throws Exception {
        for (int i=0; i<data.length; i++) data[i]=(byte)(i*97);
        streams(new CRC32());
        streams(new Adler32());
        Adler32 a = new Adler32();
        a.update(data);
        a.update(ByteBuffer.wrap(data, 2, 100));
        System.out.println(a.getValue());
        try { Class.forName("java.util.zip.CRC32C"); System.out.println("CRC32C present"); }
        catch (ClassNotFoundException ex) { System.out.println("CRC32C absent"); }
    }
}

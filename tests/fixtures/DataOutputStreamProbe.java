import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutput;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.Modifier;

public class DataOutputStreamProbe {
    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream output = new DataOutputStream(bytes);
        DataOutput typed = output;
        typed.writeBoolean(false);
        typed.writeBoolean(true);
        typed.writeByte(0x1ff);
        typed.writeShort(0x8012);
        typed.writeChar(0xd834);
        typed.writeInt(0x89abcdef);
        typed.writeLong(0x8023456789abcdefL);
        typed.writeFloat(Float.intBitsToFloat(0x7fc01234));
        typed.writeDouble(Double.longBitsToDouble(0x7ff8000000000007L));
        typed.writeBytes("a\u00e9\u12fe");
        typed.writeChars("a\u00e9\u12fe");
        typed.writeUTF("x\u0000\u00a9\ud834\udd1e\udfff");
        byte[] wire = bytes.toByteArray();
        System.out.println("wire=" + output.size() + "/" + hex(wire));

        DataInputStream input = new DataInputStream(new ByteArrayInputStream(wire));
        System.out.println("read=" + input.readBoolean() + "/" + input.readBoolean() + "/" + input.readByte()
                + "/" + input.readShort() + "/" + (int) input.readChar() + "/" + input.readInt()
                + "/" + input.readLong() + "/" + Float.floatToRawIntBits(input.readFloat())
                + "/" + Double.doubleToRawLongBits(input.readDouble()));
        input.skipBytes(9);
        String decoded = input.readUTF();
        System.out.println("utf-read=" + decoded.length() + "/" + (int) decoded.charAt(1)
                + "/" + (int) decoded.charAt(5) + "/" + input.read());

        Sink sink = new Sink();
        Wrapped wrapped = new Wrapped(sink);
        wrapped.write(513);
        wrapped.write(new byte[] {3, 4});
        wrapped.writeBoolean(true);
        wrapped.writeByte(-2);
        wrapped.writeShort(0x12fe);
        wrapped.writeInt(0x12345678);
        wrapped.writeLong(0x0102030405060708L);
        wrapped.writeFloat(-0.0f);
        wrapped.writeDouble(-0.0);
        wrapped.writeBytes("\u00e9\u02ff");
        wrapped.writeChars("\u00e9\u02ff");
        wrapped.writeUTF("a\u0000\u0800");
        wrapped.writeUTF("");
        System.out.println("callbacks=" + wrapped.callbacks + "/" + wrapped.size());
        System.out.println("sink=" + sink.log);
        wrapped.flush();
        wrapped.close();
        wrapped.close();
        String closeLog = sink.log.toString();
        System.out.println("close=" + wrapped.callbacks + "/" + closeLog.substring(closeLog.length() - 6));

        Sink fail = new Sink();
        Wrapped failure = new Wrapped(fail);
        failure.seed(42);
        fail.failAfter = 1;
        try {
            failure.writeInt(0x01020304);
            failure.writeShort(0x0506);
        } catch (IOException e) {
            System.out.println("partial=" + failure.size() + "/" + e.getMessage() + "/" + fail.log);
        }
        Sink original = new Sink();
        Sink replacement = new Sink();
        Wrapped changing = new Wrapped(original);
        original.switcher = changing;
        original.replacement = replacement;
        changing.writeInt(0x11223344);
        changing.writeByte(50);
        System.out.println("switch=" + original.log + "/" + replacement.log + "/" + changing.size());

        wrapped = new Wrapped(new Sink());
        wrapped.seed(Integer.MAX_VALUE - 1);
        wrapped.writeShort(42);
        System.out.println("saturation=" + wrapped.size());
        wrapped.writeByte(42);
        System.out.println("still-saturated=" + wrapped.size());

        for (int mode = 0; mode < 4; mode++) {
            Sink target = new Sink();
            Wrapped strings = new Wrapped(target);
            try {
                if (mode == 0) strings.writeUTF(repeat('\u0800', 21845));
                if (mode == 1) strings.writeUTF(repeat('a', 65536));
                if (mode == 2) strings.writeUTF(null);
                if (mode == 3) strings.writeBytes(null);
                System.out.println("utf-case=" + mode + "/" + strings.size() + "/" + target.log);
            } catch (IOException | NullPointerException e) {
                System.out.println("utf-case=" + mode + "/" + strings.size() + "/" + target.log
                        + "/" + e.getClass().getName() + "/" + e.getMessage());
            }
        }

        Sink closing = new Sink();
        closing.flushError = new IOException("flush-failure");
        closing.closeError = new IOException("close-failure");
        try {
            new DataOutputStream(closing).close();
        } catch (IOException e) {
            System.out.println("suppression=" + e.getMessage() + "/" + e.getSuppressed()[0].getMessage());
        }

        System.out.println("metadata=" + Modifier.isProtected(DataOutputStream.class.getDeclaredField("written").getModifiers())
                + "/" + Modifier.isFinal(DataOutputStream.class.getMethod("writeUTF", String.class).getModifiers())
                + "/" + Modifier.isSynchronized(DataOutputStream.class.getMethod("write", int.class).getModifiers())
                + "/" + DataOutputStream.class.getMethod("writeUTF", String.class).getExceptionTypes()[0].getName());
    }

    private static String repeat(char unit, int count) {
        char[] units = new char[count];
        for (int i = 0; i < count; i++) units[i] = unit;
        return new String(units);
    }

    private static String hex(byte[] bytes) {
        StringBuilder result = new StringBuilder();
        String digits = "0123456789abcdef";
        for (byte value : bytes) {
            result.append(digits.charAt((value & 255) >>> 4)).append(digits.charAt(value & 15));
        }
        return result.toString();
    }

    private static final class Wrapped extends DataOutputStream {
        final StringBuilder callbacks = new StringBuilder();
        Wrapped(OutputStream target) { super(target); }
        void seed(int count) { written = count; }
        void target(OutputStream target) { out = target; }
        @Override public void write(int value) throws IOException { callbacks.append('i'); super.write(value); }
        @Override public void write(byte[] bytes, int off, int len) throws IOException {
            callbacks.append('b');
            super.write(bytes, off, len);
        }
        @Override public void flush() throws IOException { callbacks.append('f'); super.flush(); }
    }

    private static final class Sink extends OutputStream {
        final StringBuilder log = new StringBuilder();
        Wrapped switcher;
        Sink replacement;
        int failAfter = -1;
        IOException flushError;
        IOException closeError;
        @Override public void write(int value) throws IOException {
            record();
            log.append('i').append(value).append(',');
            if (switcher != null) switcher.target(replacement);
        }
        @Override public void write(byte[] bytes, int off, int len) throws IOException {
            record();
            log.append('b').append(bytes.length).append(':').append(off).append(':').append(len)
                    .append(':').append(len == 0 ? -1 : bytes[off] & 255).append(',');
            if (switcher != null) switcher.target(replacement);
        }
        private void record() throws IOException {
            if (failAfter == 0) throw new IOException("sink");
            if (failAfter > 0) failAfter--;
        }
        @Override public void flush() throws IOException {
            log.append("f,");
            if (flushError != null) throw flushError;
        }
        @Override public void close() throws IOException {
            log.append("c,");
            if (closeError != null) throw closeError;
        }
    }
}

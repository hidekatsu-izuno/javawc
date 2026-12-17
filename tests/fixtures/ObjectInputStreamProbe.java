import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.NotSerializableException;
import java.io.ObjectInput;
import java.io.ObjectInputStream;
import java.io.OptionalDataException;
import java.io.StreamCorruptedException;

public class ObjectInputStreamProbe {
    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream payload = new ByteArrayOutputStream();
        DataOutputStream data = new DataOutputStream(payload);
        data.writeBoolean(true);
        data.writeByte(0xfe);
        data.writeInt(0x89abcdef);
        data.writeLong(0x123456789abcdef0L);
        data.writeFloat(-0.0f);
        data.writeDouble(4.5);
        data.writeUTF("a\u0000\u00e9\ud800");
        data.writeShort(0x1234);
        byte[] values = payload.toByteArray();
        ByteArrayOutputStream wire = new ByteArrayOutputStream();
        DataOutputStream records = new DataOutputStream(wire);
        records.writeInt(0xaced0005);
        block(records, values, 0, 2, false);
        block(records, values, 2, 1, false);
        records.writeByte(0x79);
        block(records, values, 3, 0, false);
        block(records, values, 3, values.length - 3, true);
        records.writeByte(0x70);
        records.writeByte(0x78);
        Trace source = new Trace(wire.toByteArray());
        ObjectInputStream input = new ObjectInputStream(source);
        ObjectInput asInput = input;
        System.out.println("header-calls=" + source.calls);
        optional(input);
        System.out.println("first=" + asInput.readBoolean() + "/" + asInput.readUnsignedByte()
                + "/" + asInput.available());
        System.out.println("primitives=" + asInput.readInt() + "/" + asInput.readLong()
                + "/" + Float.floatToRawIntBits(asInput.readFloat()) + "/" + asInput.readDouble());
        String text = asInput.readUTF();
        System.out.println("utf=" + text.length() + "/" + (int) text.charAt(1) + "/"
                + (int) text.charAt(2) + "/" + (int) text.charAt(3));
        optional(input);
        System.out.println("boundary=" + asInput.readUnsignedShort() + "/" + asInput.read()
                + "/" + asInput.readObject() + "/" + asInput.read());
        optional(input);
        asInput.close();
        asInput.close();
        System.out.println("callbacks=" + source.calls);

        ObjectInputStream ranges = stream(0x77, 2, 10, 20, 0x7a, 0, 0, 0, 5, 30, 40, 50, 60, 70);
        byte[] output = {9, 9, 9, 9, 9, 9};
        System.out.println("bulk=" + ranges.read(output, 1, 5) + "/" + output[1] + "/" + output[2]
                + "/" + ranges.skipBytes(3));
        try {
            ranges.readFully(output, 3, 3);
        } catch (IOException e) {
            System.out.println("fully=" + e.getClass().getName() + "/" + output[3] + "/" + output[4] + "/" + output[5]);
        }

        failures();
        Custom custom = new Custom(new Trace(new byte[] {1, 2, 3, 4, 0x77, 1, 99}));
        System.out.println("custom=" + custom.header + "/" + custom.readUnsignedByte());
        System.out.println("custom-object=" + new HeaderObject(0x70, 0x77, 1, 17).readUnsignedByte());
        try {
            new HeaderObject(0x77, 1, 17);
        } catch (StreamCorruptedException e) {
            System.out.println("custom-primitive=" + e.getMessage());
        }
        System.out.println("override=" + new Substitute().readObject());
        Class<?>[] errors = ObjectInputStream.class.getMethod("readObject").getExceptionTypes();
        System.out.println("exceptions=" + errors[0].getName() + "/" + errors[1].getName()
                + "/" + StreamCorruptedException.class.getSuperclass().getName());
        NotSerializableException rejected = new NotSerializableException("type");
        System.out.println("not-serializable=" + rejected.getMessage() + "/"
                + NotSerializableException.class.getSuperclass().getName());

        byte[] body = new byte[1300];
        for (int i = 0; i < body.length; i++) body[i] = (byte) i;
        ByteArrayOutputStream large = new ByteArrayOutputStream();
        DataOutputStream encoded = new DataOutputStream(large);
        encoded.writeInt(0xaced0005);
        block(encoded, body, 0, body.length, true);
        ObjectInputStream chunked = new ObjectInputStream(new ByteArrayInputStream(large.toByteArray()));
        byte[] destination = new byte[1060];
        int available = chunked.available();
        chunked.readFully(destination);
        System.out.println("refill=" + available + "/" + (destination[1059] & 255) + "/"
                + chunked.skip(237) + "/" + chunked.readUnsignedByte() + "/" + chunked.available());
    }
    private static void failures() throws Exception {
        for (int mode = 0; mode < 9; mode++) {
            try {
                if (mode == 0) new ObjectInputStream(new ByteArrayInputStream(new byte[] {1, 2, 3, 4}));
                if (mode == 1) new ObjectInputStream(new ByteArrayInputStream(new byte[] {(byte) 0xac, (byte) 0xed, 0}));
                if (mode == 2) stream(0x77).readInt();
                if (mode == 3) stream(0x7a, 255, 255, 255, 255).read();
                if (mode == 4) stream(0x77, 5, 1).readInt();
                if (mode == 5) stream(0x65).available();
                if (mode == 6) stream().readObject();
                if (mode == 7) new ObjectInputStream(new ByteArrayInputStream(
                        new byte[] {(byte) 0xab, (byte) 0xcd, (byte) 0xef, 0x09}));
                if (mode == 8) stream(0xfa).readObject();
                System.out.println("failure=" + mode + "/ok");
            } catch (IOException e) {
                System.out.println("failure=" + mode + "/" + e.getClass().getName() + "/" + e.getMessage());
            }
        }
    }

    private static void block(DataOutputStream out, byte[] bytes, int offset, int size, boolean wide) throws IOException {
        out.writeByte(wide ? 0x7a : 0x77);
        if (wide) out.writeInt(size);
        else out.writeByte(size);
        out.write(bytes, offset, size);
    }

    private static ObjectInputStream stream(int... payload) throws IOException {
        byte[] bytes = new byte[payload.length + 4];
        bytes[0] = (byte) 0xac; bytes[1] = (byte) 0xed; bytes[3] = 5;
        for (int i = 0; i < payload.length; i++) bytes[i + 4] = (byte) payload[i];
        return new ObjectInputStream(new ByteArrayInputStream(bytes));
    }

    private static void optional(ObjectInputStream input) throws Exception {
        try {
            input.readObject();
        } catch (OptionalDataException e) {
            System.out.println("optional=" + e.eof + "/" + e.length);
        }
    }

    private static final class Trace extends ByteArrayInputStream {
        final StringBuilder calls = new StringBuilder();
        Trace(byte[] wire) { super(wire); }
        @Override public int read() { calls.append('s'); return super.read(); }
        @Override public int read(byte[] bytes, int off, int len) {
            calls.append('b').append(bytes.length).append(':').append(off).append(':').append(len).append(',');
            return super.read(bytes, off, len);
        }
        @Override public int available() { calls.append('a'); return super.available(); }
        @Override public void close() { calls.append('c'); }
    }

    private static final class Custom extends ObjectInputStream {
        int header;
        Custom(Trace source) throws IOException { super(source); }
        @Override protected void readStreamHeader() throws IOException { header = readInt(); }
    }

    private static final class Substitute extends ObjectInputStream {
        Substitute() throws IOException { super(); }
        @Override protected Object readObjectOverride() { return "replacement"; }
    }

    private static final class HeaderObject extends ObjectInputStream {
        HeaderObject(int... values) throws IOException { super(bytes(values)); }
        private static ByteArrayInputStream bytes(int[] values) {
            byte[] wire = new byte[values.length];
            for (int i = 0; i < values.length; i++) wire[i] = (byte) values[i];
            return new ByteArrayInputStream(wire);
        }
        @Override protected void readStreamHeader() throws IOException {
            try {
                if (readObject() != null) throw new AssertionError();
            } catch (ClassNotFoundException e) {
                throw new AssertionError(e);
            }
        }
    }
}

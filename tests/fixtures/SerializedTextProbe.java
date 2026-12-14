import java.io.*;
import java.util.Arrays;

public class SerializedTextProbe {
    private static String repeat(char unit, int count) {
        char[] chars = new char[count];
        Arrays.fill(chars, unit);
        return new String(chars);
    }

    private static void malformed(long length, int... payload) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream data = new DataOutputStream(bytes);
        data.writeInt(0xaced0005);
        data.writeByte(0x7c);
        data.writeLong(length);
        for (int b : payload) data.writeByte(b);
        ByteArrayInputStream source = new ByteArrayInputStream(bytes.toByteArray());
        try {
            ObjectInputStream stream = new ObjectInputStream(source);
            System.out.println(((String) stream.readObject()).length());
        } catch (IOException error) {
            System.out.println(error.getClass().getName());
        }
        System.out.println(source.available());
    }

    public static void main(String[] args) throws Exception {
        String[] values = {
            "", "\000a\u007f\u0080\u07ff\u0800\ud800b\udfff🎶", "plain",
            repeat('a', 1023) + "日", repeat('a', 1022) + "🎶",
            repeat('a', 65535), repeat('a', 65536),
            repeat('\u0800', 21845), repeat('\u0800', 21845) + "x",
            repeat('\000', 32767) + "x", repeat('\000', 32768), "end"
        };
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        for (String value : values) {
            out.writeObject(value);
            out.writeObject(value);
            out.reset();
        }
        out.close();
        byte[] wire = bytes.toByteArray();
        System.out.println(wire.length);
        System.out.println(Arrays.hashCode(wire));
        ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(wire));
        for (String value : values) {
            Object copy = in.readObject();
            if (!value.equals(copy) || copy != in.readObject()) throw new AssertionError();
        }
        in.close();
        bytes.reset();
        DataOutputStream data = new DataOutputStream(bytes);
        for (String value : values) {
            try {
                data.writeUTF(value);
            } catch (UTFDataFormatException expected) {
                System.out.println(data.size());
            }
        }
        System.out.println(Arrays.hashCode(bytes.toByteArray()));
        malformed(-1L);
        malformed(Long.MAX_VALUE);
        malformed(3, 0xe0, 'a', 0x80);
        malformed(2, 0xe0, 0x80);
        malformed(3, 0xe0, 0x80);
        malformed(1, 0x80);
    }
}

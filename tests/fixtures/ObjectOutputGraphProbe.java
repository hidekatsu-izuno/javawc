import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.Arrays;

public class ObjectOutputGraphProbe {
    static class LocalBase {
        int localOnly = 914;
    }

    static class Parent extends LocalBase implements Serializable {
        private final byte tiny = -123;
        private final short small = -23456;
        private final char unicode = 'Ω';
        private final double ratio = -0.0;
        private String sameText;
    }

    static final class Node extends Parent {
        private static final long serialVersionUID = initializedUid();
        private final boolean active;
        private final float fraction;
        private long label;
        private Object general;
        private Node next;
        private Node twin;
        private String sameText;
        private transient int ignored = 541;
        private String[] noArrayValue;

        Node(long label, String text) {
            this.label = label;
            active = true;
            fraction = Float.intBitsToFloat(0x7fa12345);
            sameText = text;
            super.sameText = text;
        }

        static long initializedUid() {
            return 12345L;
        }
    }

    private static byte[] write() throws Exception {
        ByteArrayOutputStream payload = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(payload)) {
            out.useProtocolVersion(1);
            out.writeBoolean(true);
            out.writeByte(-17);
            out.writeShort(65500);
            out.writeChar('λ');
            out.writeInt(123456789);
            out.writeLong(-76543210987654321L);
            out.writeFloat(Float.intBitsToFloat(0x7fc99999));
            out.writeDouble(-0.0);
            out.writeBytes("xΩ");
            out.writeChars("yΣ");
            out.writeUTF("data\u0000Ω");
            byte[] block = new byte[2134];
            for (int i = 0; i < block.length; i++) block[i] = (byte) (i * 31);
            out.write(block, 3, 2120);
            out.flush();
            out.writeObject(null);

            String name = new String("first\u0000Ω\ud83d\ude00");
            Node first = new Node(-7, name);
            Node peer = new Node(8, name);
            first.general = peer;
            first.next = first;
            first.twin = peer;
            peer.next = first;
            peer.twin = peer;
            out.writeObject(first);
            first.label = -97;
            out.writeObject(first);
            out.writeObject(peer);
            out.writeObject(name);
            out.writeObject(new String(name));
            out.writeObject(name);
            out.writeUnshared(first);
            out.reset();
            out.writeUnshared(first);
            out.writeObject(first);

            char[] chars = new char[69001];
            Arrays.fill(chars, 'x');
            chars[1023] = 0;
            chars[1024] = 'Ω';
            chars[2044] = 0xd83d;
            chars[2045] = 0xde00;
            chars[4093] = 0xd800;
            chars[69000] = 0xfffe;
            String longText = new String(chars);
            out.writeObject(longText);
            out.writeObject(longText);
            out.writeUTF("tail");
        }
        return payload.toByteArray();
    }

    private static void check(byte[] bytes) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            boolean booleanValue = in.readBoolean();
            byte tiny = in.readByte();
            int small = in.readUnsignedShort();
            char unit = in.readChar();
            int number = in.readInt();
            long wide = in.readLong();
            float fraction = in.readFloat();
            double ratio = in.readDouble();
            in.readByte();
            in.readByte();
            in.readChar();
            in.readChar();
            String data = in.readUTF();
            byte[] block = new byte[2120];
            in.readFully(block);
            System.out.println("block=" + booleanValue + "/" + tiny + "/" + small + "/" + (int) unit
                    + "/" + number + "/" + wide + "/" + Float.isNaN(fraction)
                    + "/" + Double.doubleToLongBits(ratio) + "/" + data.length() + "/" + block[2119]
                    + "/" + (in.readObject() == null));

            Node first = (Node) in.readObject();
            System.out.println("ordinary=" + first.label + "/" + (first.next == first)
                    + "/" + (first.twin == first.general) + "/" + (first.twin.next == first)
                    + "/" + (first.twin.twin == first.twin) + "/" + (first == in.readObject())
                    + "/" + (first.twin == in.readObject()) + "/" + first.localOnly);
            Object same = in.readObject();
            Object distinct = in.readObject();
            System.out.println("strings=" + (same == first.sameText) + "/" + (same != distinct)
                    + "/" + same.equals(distinct) + "/" + (same == in.readObject()));
            Node newHandle = (Node) in.readObject();
            Node reset = (Node) in.readObject();
            Node nested = (Node) in.readObject();
            System.out.println("unshared=" + newHandle.label + "/" + (newHandle.next == first)
                    + "/" + (reset != nested) + "/" + (reset.next == nested) + "/" + (nested.next == nested)
                    + "/" + nested.ignored + "/" + nested.active + "/" + Float.isNaN(nested.fraction));
            String longText = (String) in.readObject();
            System.out.println("long=" + longText.length() + "/" + (longText == in.readObject())
                    + "/" + longText.codePointAt(2044) + "/" + in.readUTF());
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = write();
        if (args.length != 0) {
            check(bytes);
        } else {
            System.out.write(bytes, 0, bytes.length);
            System.out.flush();
        }
    }
}

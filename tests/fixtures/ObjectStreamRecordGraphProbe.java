import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamField;
import java.io.Serializable;

public class ObjectStreamRecordGraphProbe {
    private static int constructors;
    private static int ignoredHooks;

    record Packet(String name, int zCode, short aSmall, long wide, float fraction,
            boolean enabled, byte tiny, double ratio, char unit) implements Serializable {
        private static final long serialVersionUID = 33L;
        private static final ObjectStreamField[] serialPersistentFields = {
                new ObjectStreamField("ignored", Object.class)
        };

        Packet {
            constructors++;
            zCode += 2;
        }

        private void readObject(ObjectInputStream input) { ignoredHooks++; }
        private void writeObject(ObjectOutputStream output) { ignoredHooks++; }
        private void readObjectNoData() { ignoredHooks++; }
    }

    record Empty() implements Serializable {}
    record Carrier(Back box) implements Serializable {}
    record ArrayCarrier(Object[] items) implements Serializable {}
    record Evolved(String missing, int id, byte level) implements Serializable {}
    record Label(String label) implements Serializable {}
    record Rule(int key) implements Serializable {
        Rule {
            if (key < 0) throw new IllegalArgumentException("negative key " + key);
            if (key == 0) throw new AssertionError("zero key");
        }
    }

    static final class Back implements Serializable {
        private static final long serialVersionUID = 60;
        Object reference;
    }

    static final class OldParent implements Serializable {
        private static final long serialVersionUID = 100;
        int id;
    }

    private static byte[] write() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            Packet packet = new Packet("packet-Ω", 3, (short) -22222, -5000000000003L,
                    1.25f, true, (byte) -120, -0.0, 'λ');
            out.writeObject(Packet.class);
            out.writeObject(packet);
            out.writeObject(packet);
            out.writeObject(new Empty());
            Back first = new Back();
            Carrier carrier = new Carrier(first);
            first.reference = carrier;
            out.writeObject(carrier);
            out.writeObject(first);
            out.reset();
            out.writeObject(first);
            Object[] array = new Object[2];
            ArrayCarrier link = new ArrayCarrier(array);
            array[0] = link;
            array[1] = array;
            out.writeObject(link);
            out.writeObject(link);
            out.reset();
            out.writeObject(packet);
            out.writeObject(packet);
        }
        return bytes.toByteArray();
    }

    private static void check(byte[] bytes) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            System.out.println("class=" + (in.readObject() == Packet.class));
            Packet packet = (Packet) in.readObject();
            System.out.println("values=" + packet.name() + "/" + packet.zCode() + "/" + packet.aSmall()
                    + "/" + packet.wide() + "/" + packet.fraction() + "/" + packet.enabled()
                    + "/" + packet.tiny() + "/" + packet.ratio() + "/" + (int) packet.unit()
                    + "/" + constructors + "/" + ignoredHooks);
            System.out.println("shared=" + (packet == in.readObject()) + "/" + (in.readObject() instanceof Empty));
            Carrier first = (Carrier) in.readObject();
            Back same = (Back) in.readObject();
            Back reverse = (Back) in.readObject();
            ArrayCarrier array = (ArrayCarrier) in.readObject();
            System.out.println("cycles=" + (first.box() == same) + "/" + (same.reference == null)
                    + "/" + (((Carrier) reverse.reference).box() == reverse)
                    + "/" + (array.items()[0] == null) + "/" + (array.items()[1] == array.items())
                    + "/" + (in.readObject() == array));
            Packet unshared = (Packet) in.readUnshared();
            try {
                in.readObject();
            } catch (Exception expected) {
                System.out.println("unshared=" + (unshared != packet) + "/" + constructors + "/"
                        + expected.getClass().getSimpleName() + "/" + expected.getMessage());
            }
        }

        Evolved evolved = (Evolved) forged(0).readObject();
        Evolved fromRemovedParent = (Evolved) forged(1).readObject();
        System.out.println("evolution=" + evolved.id() + "/" + evolved.missing() + "/" + evolved.level()
                + "/" + fromRemovedParent.id() + "/" + fromRemovedParent.missing());
        for (int mode = 2; mode < 6; mode++) {
            try {
                forged(mode).readObject();
                throw new AssertionError("expected failure");
            } catch (Exception | AssertionError expected) {
                Throwable cause = expected.getCause();
                System.out.println(mode + "/" + expected.getClass().getName() + "/" + expected.getMessage()
                        + (cause == null ? "" : "/" + cause.getClass().getName()));
            }
        }
    }

    private static ObjectInputStream forged(int mode) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeShort(0xaced);
        out.writeShort(5);
        out.writeByte(0x73);
        Class<?> type = mode == 2 || mode == 3 ? Rule.class : mode == 4 ? Label.class : Evolved.class;
        int count = mode == 0 ? 2 : mode == 1 ? 0 : 1;
        descriptor(out, type, 944, count);
        if (mode != 1) {
            out.writeByte(mode == 4 ? 'L' : mode == 5 ? 'B' : 'I');
            out.writeUTF(mode == 2 || mode == 3 ? "key" : mode == 4 ? "label" : "id");
        }
        if (mode == 0) {
            out.writeByte('J');
            out.writeUTF("retired");
        }
        if (mode == 4) {
            out.writeByte(0x74);
            out.writeUTF("Ljava/lang/Object;");
        }
        out.writeByte(0x78);
        if (mode == 1) {
            descriptor(out, OldParent.class, 100, 1);
            out.writeByte('I');
            out.writeUTF("id");
            out.writeByte(0x78);
        }
        out.writeByte(0x70);
        if (mode == 0) {
            out.writeInt(21);
            out.writeLong(700);
        } else if (mode == 1) {
            out.writeInt(88);
        } else if (mode == 2 || mode == 3) {
            out.writeInt(mode == 2 ? -4 : 0);
        } else if (mode == 4) {
            out.writeByte(0x75);
            descriptor(out, int[].class, 0, 0);
            out.writeByte(0x78);
            out.writeByte(0x70);
            out.writeInt(0);
        }
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }

    private static void descriptor(DataOutputStream out, Class<?> type, long uid, int count) throws Exception {
        out.writeByte(0x72);
        out.writeUTF(type.getName());
        out.writeLong(uid);
        out.writeByte(2);
        out.writeShort(count);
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

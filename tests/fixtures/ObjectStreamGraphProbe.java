import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.InvalidClassException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.Serializable;
import java.io.StreamCorruptedException;

public class ObjectStreamGraphProbe {
    private static final int FIRST_HANDLE = 0x7e0000;
    private static int baseCalls;
    private static int skippedCalls;

    static class Base {
        int initialized;

        protected Base() {
            baseCalls++;
            initialized = 41;
        }
    }

    static class Parent extends Base implements Serializable {
        private static final long serialVersionUID = 31L;
        int parent = 71;

        Parent() {
            skippedCalls++;
        }
    }

    static final class Plain extends Parent {
        private static final long serialVersionUID = 17L;
        int local = 55;

        Plain() {
            skippedCalls++;
        }
    }

    static class NoDefault {
        NoDefault(int ignored) {}
    }

    static final class Invalid extends NoDefault implements Serializable {
        private static final long serialVersionUID = 43L;

        Invalid() {
            super(1);
        }
    }

    static class ThrowingBase {
        ThrowingBase() {
            throw new IllegalStateException("base failure");
        }
    }

    static final class Throwing extends ThrowingBase implements Serializable {
        private static final long serialVersionUID = 53L;
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream wire = header(bytes);
        wire.writeByte(0x73);
        descriptor(wire, Plain.class, 17L);
        descriptor(wire, Parent.class, 31L);
        wire.writeByte(0x70);
        wire.writeByte(0x73);
        reference(wire, 0);
        reference(wire, 2);
        wire.writeByte(0x70);
        string(wire, "directory\u0000名");
        reference(wire, 4);
        wire.writeByte(0x77);
        wire.writeByte(4);
        wire.writeInt(12345);
        wire.writeByte(0x79);
        string(wire, "unshared");
        reference(wire, 0);
        wire.writeByte(0x79);
        string(wire, "shared");
        reference(wire, 0);
        wire.writeByte(0x79);
        for (int i = 0; i < 34; i++) {
            string(wire, "item-" + i);
        }
        reference(wire, 33);
        wire.writeByte(0x79);
        reference(wire, 0);

        ObjectInputStream input = open(bytes);
        Plain first = (Plain) input.readObject();
        Plain second = (Plain) input.readObject();
        System.out.println("construction=" + baseCalls + "/" + skippedCalls + "/"
                + first.initialized + "/" + first.parent + "/" + first.local);
        System.out.println("objects=" + (first != second) + "/" + (first == input.readObject())
                + "/" + (input.readObject() == null));
        Object text = input.readObject();
        System.out.println("string=" + text + "/" + (text == input.readObject()));
        System.out.println("block=" + input.readInt());
        System.out.println("unshared=" + input.readUnshared());
        try {
            input.readObject();
        } catch (InvalidObjectException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println("shared=" + input.readObject());
        try {
            input.readUnshared();
        } catch (InvalidObjectException expected) {
            System.out.println(expected.getMessage());
        }
        Object last = null;
        for (int i = 0; i < 34; i++) {
            last = input.readObject();
        }
        System.out.println("expanded=" + (last == input.readObject()));
        try {
            input.readObject();
        } catch (StreamCorruptedException expected) {
            System.out.println("discarded-handle");
        }

        invalid(Plain.class, 99L);
        invalid(Invalid.class, 43L);
        invalid(Throwing.class, 53L);
    }

    private static void invalid(Class<?> type, long uid) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream wire = header(bytes);
        wire.writeByte(0x73);
        descriptor(wire, type, uid);
        wire.writeByte(0x70);
        try {
            open(bytes).readObject();
        } catch (InvalidClassException expected) {
            System.out.println(expected.getMessage());
            if (expected.getCause() != null) {
                Throwable cause = expected.getCause();
                System.out.println(cause.getClass().getName() + "/" + cause.getCause());
            }
        }
    }

    private static DataOutputStream header(ByteArrayOutputStream output) throws Exception {
        DataOutputStream wire = new DataOutputStream(output);
        wire.writeShort(0xaced);
        wire.writeShort(5);
        return wire;
    }

    private static ObjectInputStream open(ByteArrayOutputStream bytes) throws Exception {
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }

    private static void descriptor(DataOutputStream wire, Class<?> type, long uid) throws Exception {
        wire.writeByte(0x72);
        wire.writeUTF(type.getName());
        wire.writeLong(uid);
        wire.writeByte(2);
        wire.writeShort(0);
        wire.writeByte(0x78);
    }

    private static void string(DataOutputStream wire, String value) throws Exception {
        wire.writeByte(0x74);
        wire.writeUTF(value);
    }

    private static void reference(DataOutputStream wire, int index) throws Exception {
        wire.writeByte(0x71);
        wire.writeInt(FIRST_HANDLE + index);
    }
}

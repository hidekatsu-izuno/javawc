import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.io.InvalidClassException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

public class ObjectStreamFieldsProbe {
    private static int bases;
    private static int serializableConstructors;
    private static Base latest;

    static class Base {
        final int baseValue;

        protected Base() {
            baseValue = 91;
            bases++;
            latest = this;
        }
    }

    static class Parent extends Base implements Serializable {
        private static final long serialVersionUID = 13;
        private final long wide;
        private final char character;

        Parent(long wide, char character) {
            serializableConstructors++;
            this.wide = wide;
            this.character = character;
        }

        String inherited() {
            return wide + "/" + (int) character;
        }
    }

    static final class Node extends Parent {
        private static final long serialVersionUID = 31;
        private final boolean enabled;
        private final byte tiny;
        private final short small;
        private final int number;
        private final float medium;
        private final double real;
        private final String label;
        private Node next;
        private Node sibling;
        private Object same;
        private transient int transientValue = 101;

        Node(int number, String label) {
            super(-8_765_432_109_876_543_210L, 'Ω');
            serializableConstructors++;
            this.number = number;
            this.label = label;
            enabled = true;
            tiny = -123;
            small = -23456;
            medium = -1.375f;
            real = 0.125;
        }

        String values() {
            return enabled + "/" + tiny + "/" + small + "/" + number + "/" + medium + "/" + real
                    + "/" + inherited() + "/" + baseValue + "/" + transientValue + "/" + label;
        }
    }

    static final class Evolved extends Base implements Serializable {
        private static final long serialVersionUID = 57L;
        private long number;
        private String text;
        private Node typed;
        private int untouched = 200;
    }

    public static class Generate {
        public static void main(String[] args) throws Exception {
            String label = new String("metadata-名");
            Node root = new Node(-123456789, label);
            Node peer = new Node(72, label);
            root.next = root;
            root.sibling = peer;
            root.same = peer;
            peer.next = root;
            peer.sibling = peer;
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[0]))) {
                out.writeObject(root);
                out.writeObject(root);
                out.reset();
                out.writeObject(root);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        try (ObjectInputStream input = new ObjectInputStream(
                ObjectStreamFieldsProbe.class.getResourceAsStream("/graph.bin"))) {
            Node first = (Node) input.readObject();
            System.out.println("values=" + first.values());
            System.out.println("peer=" + first.sibling.values());
            System.out.println("cycles=" + (first.next == first) + "/" + (first.sibling.next == first)
                    + "/" + (first.sibling.sibling == first.sibling) + "/" + (first.same == first.sibling)
                    + "/" + (first.sibling.same == null) + "/" + (first.label == first.sibling.label));
            System.out.println("backref=" + (first == input.readObject()));
            Node fresh = (Node) input.readObject();
            System.out.println("reset=" + (first != fresh) + "/" + (fresh.sibling.next == fresh)
                    + "/" + bases + "/" + serializableConstructors);
        }

        Evolved changed = (Evolved) stream(0).readObject();
        System.out.println("changed=" + changed.number + "/" + changed.text + "/" + changed.untouched
                + "/" + (changed.typed == null));
        try {
            stream(1).readObject();
        } catch (InvalidClassException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            stream(2).readObject();
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
            System.out.println("atomic=" + ((Evolved) latest).number);
        }
    }

    private static ObjectInputStream stream(int mode) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeShort(0xaced);
        out.writeShort(5);
        out.writeByte(0x73);
        out.writeByte(0x72);
        out.writeUTF(Evolved.class.getName());
        out.writeLong(57L);
        out.writeByte(2);
        out.writeShort(mode == 0 ? 4 : mode == 1 ? 1 : 2);
        out.writeByte(mode == 1 ? 'I' : 'J');
        out.writeUTF("number");
        if (mode == 0) {
            out.writeByte('I');
            out.writeUTF("retired");
            refField(out, "retiredRef");
        }
        if (mode != 1) {
            refField(out, mode == 0 ? "text" : "typed");
        }
        out.writeByte(0x78);
        out.writeByte(0x70);
        if (mode != 1) {
            out.writeLong(999);
            if (mode == 0) {
                out.writeInt(17);
            }
            out.writeByte(0x74);
            out.writeUTF("from older stream");
            if (mode == 0) {
                out.writeByte(0x71);
                out.writeInt(0x7e0004);
            }
        }
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }

    private static void refField(DataOutputStream out, String name) throws Exception {
        out.writeByte('L');
        out.writeUTF(name);
        out.writeByte(0x74);
        out.writeUTF("Ljava/lang/Object;");
    }
}

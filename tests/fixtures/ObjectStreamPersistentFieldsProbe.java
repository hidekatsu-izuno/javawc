import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InvalidClassException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;

public class ObjectStreamPersistentFieldsProbe {
    static final class Virtual implements Serializable {
        private static final long serialVersionUID = 31;
        private static final ObjectStreamField[] serialPersistentFields = declarations();
        transient int value;
        transient int[] first;
        transient int[] second;
        transient String text;
        transient boolean unshared;
        long differentType = 70;

        private static ObjectStreamField[] declarations() {
            return new ObjectStreamField[] {
                new ObjectStreamField("second", Object.class),
                new ObjectStreamField("text", String.class),
                new ObjectStreamField("differentType", Integer.TYPE),
                new ObjectStreamField("first", int[].class, true)
            };
        }

        private void writeObject(ObjectOutputStream output) throws IOException {
            ObjectOutputStream.PutField fields = output.putFields();
            int[] data = { 8, 4 };
            fields.put("second", data);
            fields.put("text", "virtual");
            fields.put("first", data);
            fields.put("differentType", 25);
            output.writeFields();
        }

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            ObjectInputStream.GetField fields = input.readFields();
            value = fields.get("differentType", -1);
            first = (int[]) fields.get("first", null);
            second = (int[]) fields.get("second", null);
            text = (String) fields.get("text", null);
            unshared = fields.getObjectStreamClass().getField("first").isUnshared();
        }
    }

    static final class Physical implements Serializable {
        private static final long serialVersionUID = 32;
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("text", String.class),
            new ObjectStreamField("count", Long.TYPE)
        };
        private transient long count = -11000000021L;
        private String text = "bound";
        private int ignored = 12;
    }

    static final class NullFallback implements Serializable {
        private static final long serialVersionUID = 33;
        private static final ObjectStreamField[] serialPersistentFields = null;
        int value = 71;
    }

    static final class Empty implements Serializable {
        private static final long serialVersionUID = 34;
        private static final ObjectStreamField[] serialPersistentFields = new ObjectStreamField[0];
        int value = 72;
    }

    static final class Unbound implements Serializable {
        private static final long serialVersionUID = 35;
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("absent", Integer.TYPE)
        };
    }

    static final class Duplicate implements Serializable {
        private static final long serialVersionUID = 36;
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("dup", Integer.TYPE),
            new ObjectStreamField("dup", Object.class)
        };
    }

    private static void expectInvalid(Object value) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(value);
            throw new AssertionError("invalid schema accepted");
        } catch (InvalidClassException failure) {
            System.out.println(failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(new Virtual());
            output.writeObject(new Physical());
            output.writeObject(new NullFallback());
            output.writeObject(new Empty());
        }
        byte[] wire = bytes.toByteArray();
        if (args.length == 0) {
            System.out.write(wire);
            return;
        }
        ObjectStreamField[] local = ObjectStreamClass.lookup(Virtual.class).getFields();
        System.out.println("schema=" + local[0].getName() + "/" + local[1].getName() + "/"
                + local[1].getType().getName() + "/" + local[1].isUnshared() + "/"
                + local[2].getOffset() + "/" + Virtual.serialPersistentFields[0].getName());
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(wire))) {
            Virtual virtual = (Virtual) input.readObject();
            Physical physical = (Physical) input.readObject();
            NullFallback fallback = (NullFallback) input.readObject();
            Empty empty = (Empty) input.readObject();
            System.out.println("virtual=" + virtual.value + "/" + virtual.text + "/" + virtual.first[0]
                    + "/" + virtual.second[1] + "/" + (virtual.first != virtual.second) + "/"
                    + virtual.differentType + "/" + virtual.unshared);
            System.out.println("physical=" + physical.count + "/" + physical.text + "/" + physical.ignored);
            System.out.println("fallback=" + fallback.value + "/" + empty.value);
        }
        System.out.println("duplicate=" + ObjectStreamClass.lookup(Duplicate.class).getFields().length);
        expectInvalid(new Duplicate());
        expectInvalid(new Unbound());
    }
}

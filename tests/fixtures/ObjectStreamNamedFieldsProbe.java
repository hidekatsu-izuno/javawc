import java.io.*;

public class ObjectStreamNamedFieldsProbe {
    private static final StringBuilder TRACE = new StringBuilder();
    private static ObjectStreamClass firstDescriptor;

    static final class Named implements Serializable {
        private static final long serialVersionUID = 19;
        byte b;
        char c;
        double d;
        float f;
        int i;
        long j;
        short s;
        boolean z;
        String text;
        Object tie;
        int[] values;
        String zero;

        private void writeObject(ObjectOutputStream output) throws IOException {
            try {
                output.writeFields();
                throw new AssertionError("writeFields without putFields");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            ObjectOutputStream.PutField put = output.putFields();
            TRACE.append(put == output.putFields()).append(',');
            try {
                put.put("i", 4L);
                throw new AssertionError("wrong field type accepted");
            } catch (IllegalArgumentException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            try {
                put.write(null);
                throw new AssertionError("wrong stream accepted");
            } catch (IllegalArgumentException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            try {
                output.defaultWriteObject();
                throw new AssertionError("default write after putFields");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            put.put("j", -90000000006L);
            put.put("tie", "same");
            put.put("text", "same");
            put.put("c", 'Ω');
            put.put("b", (byte) -121);
            put.put("f", -0.0f);
            put.put("d", Double.longBitsToDouble(0x7ff8000000000042L));
            put.put("s", (short) -342);
            put.put("i", 71);
            put.put("i", -42);
            put.put("values", new int[] { 9, 5 });
            output.writeFields();
            output.writeByte(61);
        }

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            ObjectInputStream.GetField fields = input.readFields();
            TRACE.append("unstored=").append(i).append(',').append("present=").append(!fields.defaulted("zero")).append(',');
            try {
                input.defaultReadObject();
                throw new AssertionError("default read after readFields");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            try {
                fields.get("i", (short) 0);
                throw new AssertionError("wrong field type accepted");
            } catch (IllegalArgumentException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            try {
                fields.defaulted("missing");
                throw new AssertionError("unknown field accepted");
            } catch (IllegalArgumentException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            b = fields.get("b", (byte) 1);
            c = fields.get("c", 'A');
            d = fields.get("d", 1.25d);
            f = fields.get("f", 0.0f);
            i = fields.get("i", 2);
            j = fields.get("j", 3L);
            s = fields.get("s", (short) 4);
            z = fields.get("z", true);
            text = (String) fields.get("text", null);
            tie = fields.get("tie", null);
            values = (int[]) fields.get("values", null);
            zero = (String) fields.get("zero", "fallback");
            ObjectStreamClass descriptor = fields.getObjectStreamClass();
            ObjectStreamField member = descriptor.getField("values");
            if (firstDescriptor == null) firstDescriptor = descriptor;
            TRACE.append(descriptor.getSerialVersionUID()).append('/').append(member.getTypeString())
                    .append('/').append(member.getType().getName()).append('/').append(member.getOffset())
                    .append('/').append(descriptor == firstDescriptor).append('/').append(input.readUnsignedByte()).append(',');
        }
    }

    static final class Evolved implements Serializable {
        private static final long serialVersionUID = 20;
        int kept;
        int fresh;
        String extra;
        transient Object removed;

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            ObjectInputStream.GetField fields = input.readFields();
            kept = fields.get("kept", -1);
            fresh = fields.get("fresh", 33);
            extra = (String) fields.get("extra", "default-extra");
            removed = fields.get("removed", null);
            ObjectStreamClass descriptor = fields.getObjectStreamClass();
            TRACE.append("evolved=").append(fields.defaulted("fresh")).append('/')
                    .append(fields.defaulted("extra")).append('/').append(fields.defaulted("removed"))
                    .append('/').append(descriptor.getFields().length).append('/')
                    .append(descriptor.getField("fresh") == null).append(',');
        }
    }

    static final class Legacy implements Serializable {
        private static final long serialVersionUID = 21;
        String value;
        private void writeObject(ObjectOutputStream output) throws IOException {
            ObjectOutputStream.PutField fields = output.putFields();
            fields.put("value", "legacy");
            fields.write(output);
        }
        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            value = (String) input.readFields().get("value", null);
        }
    }

    private static byte[] oldVersion() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream output = new DataOutputStream(bytes);
        output.writeInt(0xaced0005);
        output.writeByte(0x73);
        output.writeByte(0x72);
        output.writeUTF("ObjectStreamNamedFieldsProbe$Evolved");
        output.writeLong(20);
        output.writeByte(2);
        output.writeShort(2);
        output.writeByte('I');
        output.writeUTF("kept");
        output.writeByte('L');
        output.writeUTF("removed");
        output.writeByte(0x74);
        output.writeUTF("Ljava/lang/String;");
        output.writeByte(0x78);
        output.writeByte(0x70);
        output.writeInt(64);
        output.writeByte(0x74);
        output.writeUTF("removed-value");
        return bytes.toByteArray();
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(new Named());
            output.writeObject(new Named());
            output.writeObject(new Legacy());
        }
        byte[] wire = bytes.toByteArray();
        if (args.length == 0) {
            System.out.write(wire);
            return;
        }
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(wire))) {
            Named first = (Named) input.readObject();
            Named second = (Named) input.readObject();
            Legacy legacy = (Legacy) input.readObject();
            System.out.println(first.b + "/" + first.c + "/" + first.d + "/" + first.f + "/" + first.i
                    + "/" + first.j + "/" + first.s + "/" + first.z + "/" + first.text + "/"
                    + (first.text == first.tie) + "/" + (first.text == second.text) + "/" + first.values[0]
                    + "/" + first.zero + "/" + legacy.value);
        }
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(oldVersion()))) {
            Evolved older = (Evolved) input.readObject();
            System.out.println(older.kept + "/" + older.fresh + "/" + older.extra + "/" + older.removed);
        }
        System.out.println(TRACE);
    }
}

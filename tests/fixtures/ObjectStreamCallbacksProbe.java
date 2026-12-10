import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.NotActiveException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.OptionalDataException;
import java.io.Serializable;

public class ObjectStreamCallbacksProbe {
    private static final StringBuilder TRACE = new StringBuilder();
    private static int inspections;

    static class Parent implements Serializable {
        private static final long serialVersionUID = 1;
        int parent = 10;

        private void writeObject(ObjectOutputStream stream) throws IOException {
            TRACE.append("parent-write,");
            stream.writeInt(101);
            stream.defaultWriteObject();
            stream.writeByte(5);
        }

        private void readObject(ObjectInputStream stream) throws IOException, ClassNotFoundException {
            try {
                stream.readObject();
                throw new AssertionError("primitive block missing");
            } catch (OptionalDataException failure) {
                TRACE.append("pending-").append(failure.length).append(',');
            }
            int head = stream.readInt();
            stream.defaultReadObject();
            parent += head + stream.readUnsignedByte();
            TRACE.append("parent-read-").append(parent).append(',');
        }
    }

    static class Middle extends Parent {
        private static final long serialVersionUID = 2;
        long middle = -30000000004L;
    }

    static final class Child extends Middle {
        private static final long serialVersionUID = 3;
        int child = 13;
        Object self = this;
        transient Nested skipped;

        private void writeObject(ObjectOutputStream stream) throws IOException {
            TRACE.append("child-write,");
            stream.writeObject(new Nested("inner"));
            stream.defaultWriteObject();
            try {
                stream.defaultWriteObject();
                throw new AssertionError("duplicate default write");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            byte[] padding = new byte[1100];
            padding[1100 - 1] = 1;
            stream.write(padding);
            stream.writeObject(skipped);
            stream.writeUTF("trailing");
        }

        private void readObject(ObjectInputStream stream) throws IOException, ClassNotFoundException {
            Nested nested = (Nested) stream.readObject();
            TRACE.append(nested.value).append('-').append(parent).append('-').append(middle).append(',');
            stream.defaultReadObject();
            try {
                stream.defaultReadObject();
                throw new AssertionError("duplicate default read");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            TRACE.append("child-read-").append(child).append('-').append(self == this).append(',');
        }
    }

    static final class Nested implements Serializable {
        private static final long serialVersionUID = 4;
        String value;

        Nested(String value) {
            this.value = value;
        }

        private void writeObject(ObjectOutputStream stream) throws IOException {
            stream.defaultWriteObject();
            stream.writeByte(24);
        }

        private void readObject(ObjectInputStream stream) throws IOException, ClassNotFoundException {
            stream.defaultReadObject();
            inspections += stream.readUnsignedByte();
            if (stream.read() != -1) {
                throw new AssertionError("missing block EOF");
            }
            try {
                stream.readObject();
                throw new AssertionError("read beyond callback block");
            } catch (OptionalDataException failure) {
                TRACE.append("nested-end-").append(failure.eof).append(',');
            }
        }
    }

    static final class ReadOnly implements Serializable {
        private static final long serialVersionUID = 5;
        int number = 20;

        private void readObject(ObjectInputStream stream) throws IOException, ClassNotFoundException {
            stream.defaultReadObject();
            int eof = stream.read();
            int ready = stream.available();
            try {
                stream.readObject();
                throw new AssertionError("read beyond default fields");
            } catch (OptionalDataException failure) {
                TRACE.append("implicit-end-").append(eof).append('-').append(ready).append('-')
                        .append(failure.eof).append(',');
            }
        }
    }

    static final class WriteOnly implements Serializable {
        private static final long serialVersionUID = 6;
        short number = 31;

        private void writeObject(ObjectOutputStream stream) throws IOException {
            stream.defaultWriteObject();
            stream.writeUTF("unread");
        }
    }

    static final class CustomOnly implements Serializable {
        private static final long serialVersionUID = 7;
        int ignored = 34;
        transient long restored;

        private void writeObject(ObjectOutputStream stream) throws IOException {
            stream.writeLong(20406080);
        }

        private void readObject(ObjectInputStream stream) throws IOException {
            restored = stream.readLong();
        }
    }

    private static byte[] write() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream stream = new ObjectOutputStream(bytes)) {
            try {
                stream.defaultWriteObject();
                throw new AssertionError("defaultWriteObject outside callback");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            Child child = new Child();
            child.skipped = new Nested("skipped");
            stream.writeObject(child);
            stream.writeObject(child.skipped);
            stream.writeObject(new ReadOnly());
            stream.writeObject(new WriteOnly());
            stream.writeObject(new CustomOnly());
            stream.writeObject("done");
        }
        return bytes.toByteArray();
    }

    private static void read(byte[] bytes) throws Exception {
        try (ObjectInputStream stream = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            try {
                stream.defaultReadObject();
                throw new AssertionError("defaultReadObject outside callback");
            } catch (NotActiveException failure) {
                TRACE.append(failure.getMessage()).append(',');
            }
            Child child = (Child) stream.readObject();
            Nested skipped = (Nested) stream.readObject();
            ReadOnly readOnly = (ReadOnly) stream.readObject();
            WriteOnly writeOnly = (WriteOnly) stream.readObject();
            CustomOnly custom = (CustomOnly) stream.readObject();
            System.out.println(child.parent + "/" + child.middle + "/" + child.child + "/" + (child.self == child));
            System.out.println(skipped.value + "/" + inspections + "/" + readOnly.number + "/" + writeOnly.number
                    + "/" + custom.ignored + "/" + custom.restored + "/" + stream.readObject());
        }
        System.out.println(TRACE);
    }

    public static void main(String[] args) throws Exception {
        byte[] wire = write();
        if (args.length == 0) {
            System.out.write(wire);
        } else {
            read(wire);
        }
    }
}

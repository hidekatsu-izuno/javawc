import java.io.*;
import java.io.ObjectInputFilter.Status;

public class ObjectInputFilterProbe {
    static class Box implements Serializable {
        byte[] bytes;
        Box(byte[] bytes) { this.bytes = bytes; }
    }

    static class Replacement implements Serializable {
        private Object readResolve() {
            return new int[7];
        }
    }

    static byte[] serialize(Object value) throws IOException {
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buffer)) {
            out.writeObject(value);
            out.writeObject(value);
        }
        return buffer.toByteArray();
    }

    static ObjectInputStream input(byte[] data) throws IOException {
        return new ObjectInputStream(new ByteArrayInputStream(data));
    }

    static void reject(byte[] data, ObjectInputFilter filter) throws Exception {
        try (ObjectInputStream in = input(data)) {
            in.setObjectInputFilter(filter);
            in.readObject();
            throw new AssertionError("filter did not reject");
        } catch (InvalidClassException ex) {
            System.out.println(ex.getMessage() + "/" + (ex.getCause() instanceof IllegalArgumentException));
        }
    }

    static void trace(byte[] data) throws Exception {
        try (ObjectInputStream in = input(data)) {
            ObjectInputFilter filter = info -> {
                Class<?> type = info.serialClass();
                System.out.println((type == null ? "-" : type.getName()) + "/" + info.arrayLength()
                    + "/" + info.depth() + "/" + info.references() + "/" + info.streamBytes());
                return info.arrayLength() < 0 ? Status.UNDECIDED : Status.ALLOWED;
            };
            System.out.println(in.getObjectInputFilter() == null);
            in.setObjectInputFilter(filter);
            System.out.println(in.getObjectInputFilter() == filter);
            try {
                in.setObjectInputFilter(null);
                throw new AssertionError();
            } catch (IllegalStateException ex) {
                System.out.println(ex.getMessage());
            }
            System.out.println(in.readObject() == in.readObject());
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] payload = {1, 2, 3};
        byte[] array = serialize(payload);
        trace(array);
        byte[] box = serialize(new Box(payload));
        trace(box);
        reject(box, info -> info.serialClass() == Box.class ? Status.REJECTED : Status.ALLOWED);
        reject(array, info -> info.arrayLength() > 2 ? Status.REJECTED : Status.UNDECIDED);
        reject(serialize(new Replacement()), info ->
            info.serialClass() == int[].class && info.arrayLength() == 7
                ? Status.REJECTED : Status.UNDECIDED);
        reject(array, info -> null);
        reject(array, info -> { throw new IllegalArgumentException(); });
        try (ObjectInputStream in = input(serialize("abc"))) {
            in.readObject();
            try {
                in.setObjectInputFilter(null);
                throw new AssertionError();
            } catch (IllegalStateException ex) {
                System.out.println(ex.getMessage());
            }
        }
    }
}

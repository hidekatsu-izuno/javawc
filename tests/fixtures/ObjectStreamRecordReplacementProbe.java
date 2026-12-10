import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

public class ObjectStreamRecordReplacementProbe {
    private static int constructors;
    private static int resolutions;

    record Outbound(int value) implements Serializable {
        private Object writeReplace() {
            return new Inbound(value + 1);
        }
    }

    record Inbound(int value) implements Serializable {
        Inbound {
            constructors++;
        }
        private Object readResolve() {
            resolutions++;
            return "record-" + value;
        }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        Outbound original = new Outbound(23);
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject(original);
            output.writeObject(original);
        }
        byte[] written = bytes.toByteArray();
        if (args.length == 0) {
            System.out.write(written);
            return;
        }
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(written))) {
            Object value = input.readObject();
            System.out.println(value + "/" + (value == input.readObject()) + "/" + constructors + "/" + resolutions);
        }
    }
}

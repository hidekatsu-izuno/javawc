import java.io.*;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;

@SuppressWarnings("removal")
public class IoValidationProbe {
    private static String trace = "";

    static final class Check implements ObjectInputValidation {
        final String name;
        Check(String name) { this.name = name; }
        public void validateObject() throws InvalidObjectException {
            trace += name;
            if ("X".equals(name)) throw new InvalidObjectException("invalid");
        }
    }

    static final class Node implements Serializable {
        @Serial private static final long serialVersionUID = 1;
        String name;
        Node child;
        Node(String name, Node child) { this.name = name; this.child = child; }

        @Serial private void readObject(ObjectInputStream stream)
                throws IOException, ClassNotFoundException {
            stream.defaultReadObject();
            try {
                stream.registerValidation(null, 3);
                throw new AssertionError();
            } catch (InvalidObjectException expected) {
                trace += "-";
            }
            trace += name;
            stream.registerValidation(new Check(name), 10);
            stream.registerValidation(new Check("L"), -1);
            stream.registerValidation(new Check("H"), 11);
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(System.console() == null);
        System.out.println(Console.class.getName());
        System.out.println(Serial.class.getAnnotation(Retention.class).value());
        System.out.println(Serial.class.getAnnotation(Target.class).value()[0]);
        System.out.println(ObjectStreamConstants.class.isAssignableFrom(ObjectInputStream.class));
        System.out.println(ObjectStreamConstants.class.getField("STREAM_MAGIC").getShort(null));
        System.out.println(ObjectStreamConstants.SUBSTITUTION_PERMISSION.getName());
        System.out.println(ObjectStreamConstants.SUBCLASS_IMPLEMENTATION_PERMISSION.getName());
        System.out.println(ObjectStreamConstants.SERIAL_FILTER_PERMISSION.getName());
        SerializablePermission permission = new SerializablePermission("test.*", "ignored");
        System.out.println(permission.implies(new SerializablePermission("test.read")));
        System.out.println(permission.implies(new RuntimePermission("test.read")));
        System.out.println("actions=" + permission.getActions());
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream output = new ObjectOutputStream(bytes);
        output.writeObject(new Node("A", new Node("B", null)));
        output.writeObject(new Node("X", null));
        output.writeObject(new Node("C", null));
        output.close();
        ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        try {
            input.registerValidation(new Check("bad"), 0);
            throw new AssertionError();
        } catch (NotActiveException expected) {
            System.out.println("inactive");
        }
        input.readObject();
        System.out.println(trace);
        try {
            input.readObject();
            throw new AssertionError();
        } catch (InvalidObjectException expected) {
            System.out.println(trace + ":" + expected.getMessage());
        }
        input.readUnshared();
        System.out.println(trace);
        input.close();
    }
}

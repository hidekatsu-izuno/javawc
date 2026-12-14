import java.io.*;

public class StartupFilterProbe {
    public static void main(String[] args) throws Exception {
        System.setProperty("jdk.serialFilter", "*");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new int[3]);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            ObjectInputFilter filter = ObjectInputFilter.Config.getSerialFilter();
            System.out.println(filter);
            System.out.println(filter == in.getObjectInputFilter());
            in.readObject();
            throw new AssertionError();
        } catch (InvalidClassException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ObjectInputFilter.Config.setSerialFilter(info -> ObjectInputFilter.Status.ALLOWED);
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

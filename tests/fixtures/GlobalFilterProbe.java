import java.io.*;
import java.io.ObjectInputFilter.Config;

public class GlobalFilterProbe {
    static ObjectInputStream stream() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new int[4]);
        }
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }

    public static void main(String[] args) throws Exception {
        ObjectInputFilter filter = info -> info.arrayLength() > 3
            ? ObjectInputFilter.Status.REJECTED : ObjectInputFilter.Status.UNDECIDED;
        System.out.println(Config.getSerialFilter() == null);
        try {
            Config.setSerialFilter(null);
        } catch (NullPointerException ex) {
            System.out.println("null");
        }
        try (ObjectInputStream before = stream()) {
            Config.setSerialFilter(filter);
            System.out.println(Config.getSerialFilter() == filter);
            System.out.println(before.getObjectInputFilter() == null);
            System.out.println(((int[]) before.readObject()).length);
        }
        try {
            Config.setSerialFilter(filter);
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        try (ObjectInputStream in = stream()) {
            System.out.println(in.getObjectInputFilter() == filter);
            in.readObject();
        } catch (InvalidClassException ex) {
            System.out.println(ex.getMessage());
        }
        try (ObjectInputStream in = stream()) {
            in.setObjectInputFilter(info -> ObjectInputFilter.Status.ALLOWED);
            System.out.println(((int[]) in.readObject()).length);
        }
        try (ObjectInputStream in = stream()) {
            try {
                in.setObjectInputFilter(null);
            } catch (IllegalStateException ex) {
                System.out.println(ex.getMessage());
            }
            System.out.println(in.getObjectInputFilter() == filter);
        }
    }
}

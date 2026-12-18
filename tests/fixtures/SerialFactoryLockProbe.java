import java.io.*;
import java.io.ObjectInputFilter.Config;

public class SerialFactoryLockProbe {
    public static void main(String[] args) throws Exception {
        try (var in = new ObjectInputStream(new ByteArrayInputStream(new byte[0]))) {
            throw new AssertionError();
        } catch (EOFException expected) {
            System.out.println("empty");
        }
        try {
            Config.setSerialFilterFactory((old, next) -> next);
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected);
        }
    }
}

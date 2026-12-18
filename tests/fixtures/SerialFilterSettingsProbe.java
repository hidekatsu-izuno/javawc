import java.io.*;
import java.io.ObjectInputFilter.Config;
import java.security.Security;

public class SerialFilterSettingsProbe {
    static void check(int step) throws Exception {
        try {
            switch (step) {
                case 0: System.out.println("pattern " + Config.createFilter("!*")); break;
                case 1: System.out.println("global " + Config.getSerialFilter()); break;
                case 2: Config.setSerialFilter(null); break;
                case 3: Config.setSerialFilter(Config.createFilter("maxdepth=2")); break;
                case 4: System.out.println("after " + Config.getSerialFilter()); break;
                case 5:
                    byte[] header = {(byte) 0xac, (byte) 0xed, 0, 5};
                    try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(header))) {
                        System.out.println("stream " + in.getObjectInputFilter());
                    }
                    break;
            }
        } catch (ExceptionInInitializerError e) {
            System.out.println(step + " init " + e.getCause());
        } catch (NoClassDefFoundError | RuntimeException e) {
            System.out.println(step + " " + e);
        }
    }
    public static void main(String[] args) throws Exception {
        System.setProperty("jdk.serialFilter", "maxarray=999");
        if (args.length != 0) Security.setProperty("jdk.serialFilter", args[0]);
        check(0);
        Security.setProperty("jdk.serialFilter", "maxarray=777");
        for (int i = 1; i <= 5; i++) check(i);
    }
}

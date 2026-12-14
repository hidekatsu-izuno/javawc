import java.io.InputStream;
import java.util.Properties;

public class FixedPropertiesProbe {
    static int calculate(int x) throws Exception {
        Properties p = new Properties();
        try (InputStream in = FixedPropertiesProbe.class.getResourceAsStream("/settings.properties")) {
            p.load(in);
        }
        return x * Integer.parseInt(p.getProperty("limit")) + p.getProperty("label").length();
    }

    static long offset() throws Exception {
        Properties p = new Properties();
        p.load(FixedPropertiesProbe.class.getResourceAsStream("settings.properties"));
        return Long.parseLong(p.getProperty("offset"));
    }

    static boolean enabled() throws Exception {
        Properties p = new Properties();
        p.load(FixedPropertiesProbe.class.getResourceAsStream("settings.properties"));
        return Boolean.parseBoolean(p.getProperty("enabled"));
    }

    static int choose(int x) throws Exception {
        Properties p = new Properties();
        p.load(FixedPropertiesProbe.class.getResourceAsStream("/settings.properties"));
        if (Boolean.parseBoolean(p.getProperty("enabled", "false"))) {
            if (Integer.parseInt(p.getProperty("limit")) > 100) {
                return x + Integer.parseInt(p.getProperty("bonus", "+7"));
            }
            return x - 1;
        }
        return 0;
    }

    public static void main(String[] args) throws Exception {
        System.out.println(calculate(9));
        System.out.println(offset());
        System.out.println(enabled());
        System.out.println(choose(42));
    }
}

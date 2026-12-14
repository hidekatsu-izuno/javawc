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

    private static int readLimit(Properties values) {
        return Integer.parseInt(values.getProperty("limit"));
    }

    private static int forward(Properties values) {
        return readLimit(values);
    }

    private static boolean isEnabled(Properties values) {
        return Boolean.parseBoolean(values.getProperty("enabled", "false"));
    }

    private static long readOffset(Properties values) {
        return Long.parseLong(values.getProperty("offset"));
    }

    static long aliases() throws Exception {
        Properties p = new Properties();
        Properties before = p;
        try (InputStream in = FixedPropertiesProbe.class.getResourceAsStream("settings.properties")) {
            before.load(in);
        }
        Properties after = before;
        if (isEnabled(after)) {
            return readOffset(p) + forward(after) + before.getProperty("label").length();
        }
        return 0;
    }

    static int direct() throws Exception {
        Properties p = new Properties();
        Properties read = p;
        read.load(FixedPropertiesProbe.class.getResourceAsStream("settings.properties"));
        Properties alias = read;
        return forward(alias) + Integer.parseInt(p.getProperty("bonus", "3"));
    }

    public static void main(String[] args) throws Exception {
        System.out.println(calculate(9));
        System.out.println(offset());
        System.out.println(enabled());
        System.out.println(choose(42));
        System.out.println(aliases());
        System.out.println(direct());
    }
}

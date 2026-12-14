import java.io.InputStream;
import java.util.Properties;

public class IndexedPropertiesProbe {
    static String read(String key) throws Exception {
        Properties p = new Properties();
        p.load(IndexedPropertiesProbe.class.getResourceAsStream("/settings.properties"));
        return p.getProperty(key);
    }

    static String scoped(String key) throws Exception {
        Properties p = new Properties();
        try (InputStream in = IndexedPropertiesProbe.class.getResourceAsStream("settings.properties")) {
            p.load(in);
        }
        return p.getProperty(key);
    }

    public static void main(String[] args) throws Exception {
        for (String key : new String[]{"label", "limit", "missing", "", "日本", "enabled", "offset"}) {
            String value = read(key);
            String second = scoped(key);
            System.out.println(key + ":" + value + ":" + second + ":" + (value == second));
        }
        System.out.println(read("limit") == "173");
        try {
            read(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null key");
        }
    }
}

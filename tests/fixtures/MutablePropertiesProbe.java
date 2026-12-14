import java.util.Properties;

public class MutablePropertiesProbe {
    static int read(String key) throws Exception {
        Properties p = new Properties();
        p.load(MutablePropertiesProbe.class.getResourceAsStream("/settings.properties"));
        p.setProperty("limit", "19");
        return Integer.parseInt(p.getProperty(key));
    }

    static String escaped() throws Exception {
        Properties p = new Properties();
        p.load(MutablePropertiesProbe.class.getResourceAsStream("/settings.properties"));
        return p.getProperty("limit");
    }

    static int invalid() throws Exception {
        Properties p = new Properties();
        p.load(MutablePropertiesProbe.class.getResourceAsStream("/settings.properties"));
        return Integer.parseInt(p.getProperty("offset"));
    }

    static int malformed() throws Exception {
        Properties p = new Properties();
        p.load(MutablePropertiesProbe.class.getResourceAsStream("/malformed.properties"));
        return Integer.parseInt(p.getProperty("limit"));
    }

    public static void main(String[] args) throws Exception {
        System.out.println(read("limit"));
        System.out.println(escaped() == "173");
        try {
            System.out.println(invalid());
        } catch (NumberFormatException e) {
            System.out.println("overflow");
        }
        try {
            System.out.println(malformed());
        } catch (IllegalArgumentException e) {
            System.out.println("malformed");
        }
    }
}

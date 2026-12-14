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

    static Properties saved;
    static int calls;

    private static int expose(Properties p) {
        saved = p;
        return Integer.parseInt(p.getProperty("limit"));
    }

    private static int modify(Properties p) {
        calls++;
        p.setProperty("limit", "33");
        return Integer.parseInt(p.getProperty("limit"));
    }

    static int mutatedAlias() throws Exception {
        Properties p = new Properties();
        Properties before = p;
        before.load(MutablePropertiesProbe.class.getResourceAsStream("/settings.properties"));
        Properties after = before;
        return expose(p) + modify(after) + Integer.parseInt(before.getProperty("limit"));
    }

    static int reassigned(Properties replacement) throws Exception {
        Properties p = new Properties();
        p.load(MutablePropertiesProbe.class.getResourceAsStream("/settings.properties"));
        Properties alias = p;
        int a = Integer.parseInt(alias.getProperty("limit"));
        alias = replacement;
        return a + Integer.parseInt(alias.getProperty("limit"));
    }

    public static void main(String[] args) throws Exception {
        System.out.println(mutatedAlias());
        System.out.println(calls + "/" + saved.getProperty("limit"));
        System.out.println(reassigned(saved));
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

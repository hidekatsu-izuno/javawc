import java.util.Properties;

public class PreparedPropertiesProbe {
    static Properties load() throws Exception {
        Properties p = new Properties();
        p.load(PreparedPropertiesProbe.class.getResourceAsStream("/settings.properties"));
        return p;
    }

    static Properties merge(Properties defaults) throws Exception {
        Properties p = new Properties(defaults);
        p.setProperty("local", "preserved");
        p.setProperty("limit", "overwritten");
        try (java.io.InputStream in = PreparedPropertiesProbe.class.getResourceAsStream("/settings.properties")) {
            p.load(in);
        }
        return p;
    }

    static String local(String key) throws Exception {
        Properties p = new Properties();
        p.setProperty("local", "preserved");
        p.load(PreparedPropertiesProbe.class.getResourceAsStream("/settings.properties"));
        return p.getProperty(key);
    }

    public static void main(String[] args) throws Exception {
        Properties defaults = new Properties();
        Properties merged = merge(defaults);
        defaults.setProperty("inherited", "after-load");
        System.out.println(merged.getProperty("inherited"));
        System.out.println(merged.getProperty("local"));
        System.out.println(merged.getProperty("limit"));
        System.out.println(local("local"));
        Properties first = load();
        Properties second = load();
        String text = first.getProperty("label");
        System.out.println(first.size() + ":" + first.getProperty("limit") + ":" + text);
        System.out.println(first == second);
        System.out.println(text == first.getProperty("label"));
        System.out.println(text == second.getProperty("label"));
        first.setProperty("label", "updated");
        System.out.println(first.getProperty("label") + ":" + second.getProperty("label"));
    }
}

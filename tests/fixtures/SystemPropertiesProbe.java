import java.nio.charset.Charset;
import java.util.Map;
import java.util.Properties;

public final class SystemPropertiesProbe {
    private static final String LAUNCH = "javawc.properties.probe";
    private static final String KEY = "javawc.properties.updated";

    public static void main(String[] args) {
        Charset charset = Charset.defaultCharset();
        String separator = System.lineSeparator();
        System.setProperty("line.separator", "changed");
        System.out.println("separator=" + (separator == System.lineSeparator()) + "/"
            + System.getProperty("line.separator"));
        System.setProperty(KEY, "before");
        Properties initial = System.getProperties();
        System.out.println("initial=" + (initial == System.getProperties()) + "/" + initial.getProperty(LAUNCH)
            + "/" + initial.getProperty(KEY) + "/" + initial.getProperty("file.separator"));
        System.out.println("table=" + initial.toString().contains(KEY + "=before"));

        initial.put(KEY, "map");
        System.out.println("set=" + System.setProperty(KEY, "system") + "/" + initial.getProperty(KEY));
        for (Map.Entry<Object, Object> entry : initial.entrySet()) {
            if (KEY.equals(entry.getKey())) entry.setValue("entry");
        }
        System.out.println("clear=" + System.clearProperty(KEY) + "/" + initial.containsKey(KEY));
        initial.put(KEY, 42);
        System.out.println("nonString=" + System.getProperty(KEY) + "/" + System.getProperty(KEY, "default"));
        try {
            System.setProperty(KEY, "replacement");
        } catch (ClassCastException expected) {
            System.out.println("cast=" + initial.getProperty(KEY));
        }
        initial.setProperty("file.encoding", "ISO-8859-1");
        System.out.println("charset=" + Charset.defaultCharset().equals(charset)
            + "/" + System.getProperty("file.encoding"));

        Properties defaults = new Properties();
        defaults.setProperty(KEY, "inherited");
        Properties replacement = new Properties(defaults);
        replacement.setProperty("replacement", "value");
        System.setProperties(replacement);
        System.out.println("replace=" + (System.getProperties() == replacement)
            + "/" + System.getProperty(KEY) + "/" + System.getProperty("replacement")
            + "/" + System.getProperty(LAUNCH));
        System.out.println("override=" + System.setProperty(KEY, "overridden")
            + "/" + replacement.getProperty(KEY) + "/" + System.clearProperty(KEY)
            + "/" + System.getProperty(KEY));
        System.setProperties(null);
        System.out.println("reset=" + (System.getProperties() != replacement)
            + "/" + System.getProperty(LAUNCH) + "/" + System.getProperty(KEY)
            + "/" + System.getProperty("replacement"));
        System.out.println("separator-reset=" + (separator == System.lineSeparator()));
    }
}

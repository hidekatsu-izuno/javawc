import java.io.ByteArrayInputStream;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import java.util.PropertyResourceBundle;

public class BundleEncodingProbe {
    private static final String KEY = "java.util.PropertyResourceBundle.encoding";

    private static void read() throws Exception {
        byte[] data = "name=é".getBytes(StandardCharsets.UTF_8);
        PropertyResourceBundle bundle = new PropertyResourceBundle(new ByteArrayInputStream(data));
        System.out.println(bundle.getString("name").length());
    }

    public static void main(String[] args) throws Exception {
        System.clearProperty(KEY);
        switch (args[0]) {
            case "default":
                read();
                System.setProperty(KEY, "ISO-8859-1");
                break;
            case "reader":
                System.setProperty(KEY, "iso-8859-1");
                PropertyResourceBundle bundle = new PropertyResourceBundle(new StringReader("name=é"));
                System.out.println(bundle.getString("name").length());
                System.clearProperty(KEY);
                break;
            case "initialize":
                System.setProperty(KEY, "ISO-8859-1");
                Class.forName("java.util.PropertyResourceBundle");
                System.setProperty(KEY, "UTF-8");
                break;
            case "load":
                Class.forName("java.util.PropertyResourceBundle", false, null);
                System.setProperty(KEY, "ISO-8859-1");
                break;
            default: throw new AssertionError();
        }
        read();
        System.clearProperty(KEY);
        read();
    }
}

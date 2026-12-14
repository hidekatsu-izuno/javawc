import java.util.Locale;
import java.util.ResourceBundle;
import java.util.MissingResourceException;

public class PackedBundleProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        System.setProperty("java.util.PropertyResourceBundle.encoding", "ISO-8859-1");
        ResourceBundle first = ResourceBundle.getBundle("PackedWords", Locale.FRENCH);
        String value = first.getString("label");
        System.out.println(first.getString("key name") + ":" + first.getString("dup"));
        System.out.println(value.length() + ":" + (int)value.charAt(0) + ":" + (int)value.charAt(1));
        System.out.println(first.getString("empty").length());
        System.out.println(first == ResourceBundle.getBundle("PackedWords", Locale.FRENCH));
        ResourceBundle.clearCache();
        ResourceBundle again = ResourceBundle.getBundle("PackedWords", Locale.FRENCH);
        System.out.println(first == again);
        System.out.println(value == again.getString("label"));
        System.out.println(value.equals(again.getString("label")));
        System.out.println(again.getString("dup"));
        System.out.println(ResourceBundle.getBundle("PackedWords", Locale.ROOT).getString("dup"));
        System.setProperty("java.util.PropertyResourceBundle.encoding", "UTF-8");
        System.out.println(ResourceBundle.getBundle("LocaleWords", Locale.ROOT).getString("name").length());
        try {
            ResourceBundle.getBundle("MalformedWords", Locale.ROOT);
            throw new AssertionError();
        } catch (MissingResourceException expected) {
            System.out.println("malformed");
        }
    }
}

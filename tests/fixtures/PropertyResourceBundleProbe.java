import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.StringReader;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.PropertyResourceBundle;
import java.util.ResourceBundle;

public class PropertyResourceBundleProbe {
    public static void main(String[] args) throws IOException {
        ResourceBundle localized = ResourceBundle.getBundle("words.Messages", Locale.FRANCE);
        System.out.println(localized instanceof PropertyResourceBundle);
        System.out.println(localized.getBaseBundleName() + " " + localized.getLocale());
        System.out.println(localized.getString("override") + " " + localized.getString("root"));
        System.out.println(localized.getString("escaped key") + " " + localized.getString("continued"));
        System.out.println(localized.getString("unicode") + " " + localized.getString("repeated"));
        System.out.println(localized.keySet().size());
        System.out.println(ResourceBundle.getBundle("words.Messages", Locale.FRANCE) == localized);
        ResourceBundle.clearCache();
        System.out.println(ResourceBundle.getBundle("words.Messages", Locale.FRANCE) == localized);

        ResourceBundle standalone = new PropertyResourceBundle(
            new StringReader("  !comment\r\nkey\\:one : plain\r\nunicode=\\uD83D\\uDE00\nempty\n"));
        System.out.println(standalone.getString("key:one") + " "
            + standalone.getString("unicode") + " " + standalone.getString("empty").isEmpty());

        byte[] data = { 107, 61, (byte) 0xe9 };
        try {
            ResourceBundle legacy = new PropertyResourceBundle(new ByteArrayInputStream(data));
            System.out.println(legacy.getString("k"));
        } catch (IOException error) {
            System.out.println(error.getClass().getName() + " " + error.getMessage());
        }

        try {
            ResourceBundle.getBundle("words.Broken", Locale.ROOT);
        } catch (MissingResourceException error) {
            System.out.println(error.getCause().getClass().getName() + " " + error.getCause().getMessage());
        }

        ResourceBundle recovered = ResourceBundle.getBundle("words.Messages", Locale.JAPAN);
        System.out.println(recovered.getLocale() + " " + recovered.getString("override"));
    }
}

import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.ResourceBundle;

public class NamedResourceBundleProbe {
    public static class Words extends ListResourceBundle {
        @Override protected Object[][] getContents() {
            return new Object[][] { { "base", "root" }, { "override", "base" } };
        }
    }

    public static class Words_fr extends ListResourceBundle {
        @Override protected Object[][] getContents() {
            return new Object[][] { { "override", "French" }, { "parent", "inherited" } };
        }
    }

    public static class Words_fr_CA extends ListResourceBundle {
        @Override protected Object[][] getContents() {
            return new Object[][] { { "override", "Canadian" } };
        }
    }

    public static class Words_iw extends ListResourceBundle {
        @Override protected Object[][] getContents() {
            return new Object[][] { { "override", "Hebrew" } };
        }
    }

    static void printBundle(ResourceBundle bundle) {
        System.out.println(bundle.getLocale() + " " + bundle.getString("override")
            + " " + bundle.getString("base") + " " + bundle.getBaseBundleName());
    }

    public static void main(String[] args) {
        String base = args.length == 0 ? "NamedResourceBundleProbe$Words" : args[0];
        Locale canadian = new Locale("FR", "ca");
        System.out.println(canadian.getLanguage() + " " + canadian.getCountry()
            + " " + canadian.toString() + " " + canadian.hashCode());
        System.out.println(canadian.equals(Locale.CANADA_FRENCH));
        System.out.println(Locale.PRC == Locale.CHINA && Locale.TAIWAN == Locale.TRADITIONAL_CHINESE);
        System.out.println(Locale.getDefault());
        ResourceBundle bundle = ResourceBundle.getBundle(base, canadian);
        printBundle(bundle);
        System.out.println(bundle.getString("parent"));
        System.out.println(bundle == ResourceBundle.getBundle(base, Locale.CANADA_FRENCH));
        printBundle(ResourceBundle.getBundle(base, Locale.FRENCH));
        printBundle(ResourceBundle.getBundle(base, Locale.GERMANY));
        printBundle(ResourceBundle.getBundle(base, Locale.ROOT));
        printBundle(ResourceBundle.getBundle(base));
        printBundle(ResourceBundle.getBundle(base, new Locale("he")));
        Locale.setDefault(Locale.FRENCH);
        printBundle(ResourceBundle.getBundle(base, Locale.ITALY));
        printBundle(ResourceBundle.getBundle(base));
        ResourceBundle.clearCache();
        System.out.println(bundle == ResourceBundle.getBundle(base, canadian));
        try {
            ResourceBundle.getBundle(base + "Missing", canadian);
        } catch (MissingResourceException error) {
            System.out.println(error.getMessage() + " " + error.getClassName()
                + " " + error.getKey().isEmpty() + " " + (error.getCause() == null));
        }
        try {
            ResourceBundle.getBundle(base, (Locale) null);
        } catch (NullPointerException error) {
            System.out.println("null locale");
        }
    }
}

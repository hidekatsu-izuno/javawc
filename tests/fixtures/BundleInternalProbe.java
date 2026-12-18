import java.util.*;

public class BundleInternalProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        for (String name : new String[]{
                "sun.util.logging.resources.logging",
                "sun.util.resources.CurrencyNames",
                "sun.util.resources.LocaleNames",
                "sun.util.resources.TimeZoneNames",
                "sun.text.resources.FormatData",
                "sun.security.util.Resources",
                "com.sun.accessibility.internal.resources.accessibility",
                "javax.accessibility.AccessibleResourceBundle"}) {
            for (Locale locale : new Locale[]{Locale.ROOT, Locale.JAPAN}) {
                try {
                    ResourceBundle b = ResourceBundle.getBundle(name, locale);
                    System.out.println(name + " " + locale + " " + b.getClass().getName()
                        + " " + b.getLocale() + " " + b.keySet().size());
                } catch (MissingResourceException e) {
                    Throwable cause = e.getCause();
                    System.out.println(name + " " + locale + " missing "
                        + (cause == null ? "-" : cause.getClass().getName()));
                }
            }
        }
    }
}
